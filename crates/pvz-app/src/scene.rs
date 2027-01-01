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

use pvz_audio::MusicTune;
use pvz_core::board::Board;
use pvz_core::cutscene::{compute_durations, Cutscene, IntroFacts};
use pvz_core::enums::{ChallengePage, GameMode, SeedType};
use pvz_core::save::player::PlayerInfo;
use pvz_ui::seed_chooser::{ChooserContext, SeedChooserScreen};
use pvz_ui::selector::{AppFacts, SelectorButton, SelectorState};
use pvz_ui::title::{sprout_layout, QuickLoadDestination, SproutLayout, TitleAction, TitleScreen};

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
    /// ref: SCENE_ZOMBIES_WON -- the lost-game cut scene (CutScene.cpp:1455-1522)
    ZombiesWon,
    /// ref: SCENE_AWARD -- the level-end award screen (LawnApp.cpp:469-477)
    Award,
    /// an overlay is up: store/almanac/zen/options return here on close
    Overlay(OverlayKind),
}

/// The overlays the M5 flow opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Store,
    Almanac {
        seed: SeedType,
        zombie: i32,
    },
    Options,
    ZenGarden,
    /// ref: GameSelector.cpp:1217-1220 -- the help note over the day lawn
    Help,
    /// ref: the selector's trophy pedestal opens the achievement list
    Achievements,
    /// ref: GameSelector.cpp:929-930 -- the zombatar door
    Zombatar,
    /// ref: LawnApp::ShowChallengeScreen -- the minigame/puzzle/survival tiles
    Challenge,
    /// ref: SeedChooserScreen.cpp:1010-1020 -- the Imitater's copy-a-seed box,
    /// opened *over* the chooser (the C++ adds it as a dialog widget, so the
    /// seed panel keeps painting underneath)
    Imitater,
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
    /// the lost-game cut scene reached its end (CutScene.cpp:1504-1521)
    ZombiesWonDone,
    /// the award screen's start button was pressed (AwardScreen.cpp:474-573)
    AwardDone,
}

// =====================================================================
// The session state
// =====================================================================

/// Everything the scene machine owns between frames.
///
/// One particle system riding a zombie body-reanimation track.
///
/// // ref: Reanimation::AttachParticleToTrack (Reanimator.cpp:1011-1019) -- the
/// shell records the track and offset when the system spawns; every tick it
/// resolves the track's current matrix and moves the system there
/// (`sync_particle_tracks`, `ParticleHolder::move_system_to`).
#[derive(Debug, Clone)]
pub struct ParticleTrackAttachment {
    pub system_id: u32,
    pub zombie_index: u32,
    pub track: &'static str,
    pub offset_x: f32,
    pub offset_y: f32,
}

pub struct AppSession {
    /// the active profile (C++ mPlayerInfo); loaded from users.dat at startup
    pub player: Option<PlayerInfo>,
    /// the title screen shell
    pub title: TitleScreen,
    /// the selector's derived state (rebuilt on profile change)
    pub selector: SelectorState,
    /// the board for the current level (None until adventure starts)
    pub board: Option<Board>,
    /// the seed chooser (built when the cutscene reaches SeedChoosing)
    pub chooser: Option<SeedChooserScreen>,
    /// ref: mApp->GetDialog(DIALOG_IMITATER) -- the copy-a-seed box
    pub imitater_dialog: Option<pvz_ui::imitater_dialog::ImitaterDialog>,
    /// the almanac dialog (built when the selector's almanac door opens)
    pub almanac: Option<pvz_ui::almanac::AlmanacDialog>,
    /// ref: `gZombieDefeated` -- which zombies the almanac has revealed. The C++
    /// rebuilds it in `AlmanacInitForPlayer` from the profile's kill counters.
    pub almanac_state: pvz_ui::almanac::AlmanacState,
    /// the store screen (built when the selector's store door opens)
    pub store: Option<pvz_ui::store::StoreScreen>,
    /// The scene the store dialog was opened over. C++ StoreScreen is a modal
    /// dialog added on top of whatever was active; Back only removes it.
    pub store_parent: Option<Scene>,
    /// the persisted settings (the options dialog reads/writes these)
    pub settings: pvz_core::settings::Settings,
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
    /// The shovel plate's rect on screen, refreshed by the shell from
    /// IMAGE_SHOVELBANK's size. The tutorial arrow and its hit test hang off
    /// it, and neither the session nor the core can read an image size.
    pub shovel_button: pvz_core::gameplay::ShovelButtonRect,
    /// ref: `WriteCurrentUserConfig()` -- a dialog answer asked the shell to
    /// persist the profile
    pub pending_user_write: bool,
    /// ref: `MakeSureMusicIsPlaying` / `StopAllMusic` from the intro's script
    pub pending_music: Option<&'static str>,
    /// a pending MusicTune-driven start (loaded saves / overlay scenes)
    pub pending_tune: Option<MusicTune>,
    /// ref: `mTutorialParticleID` -- the flashing arrow over the shovel plate.
    /// `TutorialArrowShow` spawns it and `TutorialArrowRemove` kills it, so the
    /// handle has to survive the ticks in between.
    pub tutorial_arrow: Option<u32>,
    /// The one-shot samples the dialog script asks for (the bungee scream)
    pub pending_sounds: Vec<&'static str>,
    /// ref: CutScene::CancelIntro (1038) -- StopFoley(FOLEY_DIGGER); the shell
    /// owns the foley mixer so the request has to survive to the next tick
    pub pending_stop_digger_foley: bool,
    /// ref: the selector's live hover/down door (mIsOver / mIsDown). The C++
    /// keeps it on the button; the port keeps the pair here because the draw
    /// path needs it and the buttons are not widgets.
    pub selector_hover: Option<pvz_ui::selector::SelectorButton>,
    /// ref: mIsDown -- the door is held but not yet released
    pub selector_down: Option<pvz_ui::selector::SelectorButton>,
    /// ref: `mSelectorState != SELECTOR_OPEN` -- the open animation has landed
    /// and the doors are the buttons' job (GameSelector.cpp:805-848). The C++
    /// flips it once and never back, so it is a latch and not a derived flag.
    pub selector_landed: bool,
    /// the achievement list (built when the pedestal opens)
    pub achievements: Option<pvz_ui::achievements::AchievementsList>,
    /// the help note the selector's HELP door opens.
    /// // ref: `mApp->ShowAwardScreen(AWARD_HELP_ZOMBIENOTE, false)` (1217-1220)
    pub award: Option<pvz_ui::award::AwardScreen>,
    /// the pointer in canvas pixels -- the award screen's buttons need it every
    /// tick to update their hover state
    pub pointer: (i32, i32),
    /// ref: `WidgetManager::mDownButtons & 5` -- the left button is held
    pub mouse_down: bool,

    /// the zombatar editor (built when the wood-sign door opens)
    pub zombatar: Option<pvz_ui::zombatar_screen::ZombatarScreen>,
    /// ref: mApp->mBoardResult -- how the running board ended. The C++ keeps it
    /// on the app because the award screen, the continue dialog and the save
    /// cleanup all read it after the board is gone.
    pub board_result: pvz_core::enums::BoardResult,
    /// ref: the zombies-won cut scene's clock (CutScene::mCutsceneTime)
    pub zombies_won_time: i32,
    /// ref: mApp->mLastLevelStats -- which zombies died this level, for the
    /// award screen's level note. `None` when no level has finished yet.
    pub last_level_award: Option<pvz_core::enums::AwardType>,
    /// ref: mCrazyDaveState and friends (LawnApp.cpp:2452-2940)
    pub crazy_dave: pvz_ui::crazy_dave::CrazyDave,
    /// ref: Sexy::Rand -- the app-level stream the store's chatter weights,
    /// marigold variation and hatch shake draw from. Deterministic seed.
    pub app_rng: pvz_core::rng::MTRand,
    /// ref: the Dave reanimation's mLoopCount, fed by the app layer
    pub dave_loop_count: i32,
    /// the challenge screen the minigame/puzzle/survival doors open
    pub challenge: Option<pvz_ui::challenge_screen::ChallengeScreen>,
    /// the message box on screen right now, if any
    pub dialog: Option<ModalDialog>,
    /// ref: `LawnApp::GetDialog(DIALOG_CONTINUE)` -- the "continue your saved
    /// game?" box TryLoadGame raises. It is its own widget (not a
    /// `LawnDialog` message box): three plates instead of two.
    pub continue_dialog: Option<pvz_ui::dialog::ContinueDialog>,
    /// the profile picker (the "change user" wood sign)
    pub user_dialog: Option<pvz_ui::user_dialog::UserDialog>,
    /// the create / rename box
    pub new_user_dialog: Option<pvz_ui::user_dialog::NewUserDialog>,
    /// every profile in users.dat, in the C++ map order
    pub profiles: Vec<String>,
    /// the on-disk profile store behind `profiles`/`player`
    pub profile_store: Option<crate::profile_store::ProfileStore>,
    /// ref: `mPlayerInfo->mNeedsMessageOnGameSelector` -- the completion note
    /// the selector shows once, after the doors have landed
    pub pending_selector_message: bool,
    /// the name the user dialogs are acting on (the pending delete target)
    pub pending_user: Option<String>,
    /// ref: `mSelectorState == SELECTOR_NEW_USER` -- the selector is parked
    /// waiting for a first profile, so the create box owns the screen
    pub selector_new_user: bool,
    /// ref: `CutScene::mPlacedZombies` -- the intro's street-zombie preview has
    /// been placed, so it only runs once per level
    pub cutscene_placed_zombies: bool,
    /// ref: `CutScene::mPlacedLawnItems` -- the flower pots and the rake
    pub cutscene_placed_lawn_items: bool,
    /// ref: `Board::mMenuButton` -- the in-level menu plate in the top-right
    /// corner. The C++ keeps it as a `GameButton`; the port keeps the state
    /// the draw path and the hit test read.
    pub menu_button_visible: bool,
    /// ref: `mMenuButton->mIsOver`
    pub menu_button_over: bool,
    /// ref: `mMenuButton->mIsDown`
    pub menu_button_down: bool,
    /// ref: `mMenuButton->mDisabled`
    pub menu_button_disabled: bool,
    /// ref: `Board::mStoreButton` -- the zen-garden shop plate. The C++ only
    /// creates it for the zen/tree/last-stand/upsell boards; the port wires
    /// the zen one.
    pub store_button_visible: bool,
    pub store_button_over: bool,
    pub store_button_down: bool,
    pub store_button_disabled: bool,
    /// set while the store overlay was opened from the zen garden
    pub zen_store_open: bool,
    /// true while the first-time zen tutorial is running (SetupForZenTutorial
    /// until the fertilize lesson completes)
    pub zen_tutorial: bool,
    /// Whether the options box was opened from the board's menu button (as
    /// opposed to the selector's options door). The close path returns to
    /// whichever screen raised it.
    /// // ref: `LawnApp::DoNewOptions` (610-618)
    pub options_from_board: bool,
    /// Whether the options box was opened from the seed chooser's menu plate.
    /// It is a third opener: the box draws over the pick screen and Back To
    /// Game returns there, not to the board or the selector.
    /// // ref: SeedChooserScreen.cpp:750-756 -- DoNewOptions(false) from the
    /// chooser, which runs inside SCENE_LEVEL_INTRO (so Restart and View
    /// Almanac are hidden, NewOptionsDialog.cpp:100-111)
    pub options_from_chooser: bool,
    /// Whether the almanac was opened from the in-game menu's "View Almanac"
    /// plate. // ref: `NewOptionsDialog::ButtonDepress` (311-316) -- the
    /// almanac stacks over the options box, so closing it returns there.
    pub almanac_returns_to_options: bool,
    /// Pending audible half of `Board::Pause` (Board.cpp:4648-4669): Some(true)
    /// when the pause menu froze the sound + music (GamePause / GameMusicPause),
    /// Some(false) when returning to the game wakes them again. The scene
    /// machine is headless, so the shell applies this to its audio endpoint on
    /// the next event pass (main.rs::apply_scene_events).
    pub pending_game_pause: Option<bool>,
    /// ref: PvzpFoley::CancelPausedFoley (PvzpFoley.cpp:362-379) -- the board
    /// was thrown away while paused (Restart / Main Menu), so the frozen foley
    /// instances are cancelled instead of waking for the next level.
    pub pending_cancel_paused_foley: bool,
    /// The award screen opened a level interlude (the almanac at level 15, the
    /// store at 25/35/42). When that overlay closes the adventure continues to
    /// the next level instead of returning to the selector.
    /// // ref: `AwardScreen::StartButtonPressed` (521-566)
    pub award_interlude: bool,
    /// ref: the sod-roll and Ready-Set-Plant reanimations the intro spawns.
    /// They are one-shot screen-space animations the board does not own, so the
    /// session keeps them the way `LawnApp::AddReanimation` keeps its list.
    pub cutscene_reanims: Vec<CutsceneReanim>,
    /// the title screen's own reanimations: the loading bar's sprouts and the
    /// zombie head. The C++ adds them through `mApp->AddReanimation` and the
    /// effect system draws them over the bar (TitleScreen.cpp:206-209); the
    /// port keeps them beside the intro's screen-space list and the title draw
    /// branch renders them the same way.
    pub title_reanims: Vec<CutsceneReanim>,
    /// ref: `mCutScene->mZombiesWonReanimID` (CutScene.cpp:1478-1502) -- the
    /// screen-fade brain graphic the lost cut scene adds at
    /// `(-BOARD_OFFSET, 0)`. It paints over the whole board, so it is kept
    /// apart from the intro's list.
    pub zombies_won_reanim: Option<CutsceneReanim>,
    /// ref: Board::NextWaveComing (Board.cpp:5220) -- the FINAL WAVE banner
    /// reanimation the board adds above the UI on the last wave.
    pub final_wave_reanim: Option<CutsceneReanim>,
    /// ref: Challenge::mReanimChallenge for the vase-breaker -- REANIM_HAMMER
    /// playing `anim_pot_open` at the pot's square. Runtime-only view state.
    pub challenge_mallet: Option<CutsceneReanim>,
    /// ref: `MusicTitleScreenInit` runs once, on the first-draw transition
    /// (TitleScreen.cpp:228); the flag keeps the music event one-shot.
    pub title_music_started: bool,
    /// The board's advice line (MessageWidget): the current bottom/middle
    /// hint. The board's update drives it; the render layer draws it.
    pub message: pvz_core::message::Message,
    /// ref: Board::mToolTip -- the box that follows the pointer over the seed
    /// bank. The original keeps it on the board and fills it from
    /// Board::UpdateToolTip; the port fills it here, because the text has to be
    /// translated and measured with the decoded fonts.
    pub board_tooltip: pvz_ui::tooltip::ToolTipWidget,
    /// ref: `mStartingGame` -- a mode door was pressed and the selector is
    /// running its countdown (the zombie hand rises, the adventure button
    /// flickers) before the board builds.
    pub starting_game: bool,
    /// ref: `mStartingGameCounter` -- ticks since the countdown began; the C++
    /// waits 450 before starting the level.
    pub starting_game_counter: i32,
    /// ref: `mEffectSystem->mParticleHolder` -- the live particle systems.
    ///
    /// The holder owns the systems the scene spawns (the opening cinematic's
    /// screen flash today, the board's dust and splats as they land). Each
    /// definition comes from the pak's `particles/*.xml`.
    pub particles: pvz_particle::ParticleHolder,
    /// the parsed `particles/*.xml` definitions, keyed by lower-cased pak path
    pub particle_defs: std::collections::HashMap<String, pvz_particle::ParticleDefinition>,
    /// ref: `LawnApp::mPoolEffect` -- the app-wide pool water animation state
    /// (the `mPoolCounter` phase and the regenerated 128x64 caustic texture).
    /// Shared by the board, the almanac's water-plant page and the credits.
    pub pool_effect: pvz_ui::pool_effect::PoolEffect,
    /// The live systems the board attached to a GameObject handle, as
    /// `(attachment id, effect, system id)`.
    ///
    /// // ref: the `Attachment` database (Attachment.cpp) -- the C++ keeps the
    /// attachment under `gEffectSystem->mAttachmentHolder`; the port keeps just
    /// enough of it to honour `AttachmentDetachCrossFadeParticleType`, which is
    /// what makes the award coin's bounce arrow vanish when the coin is picked
    /// up (Coin.cpp:1225-1227).
    pub particle_attachments: Vec<(u32, pvz_particle::ParticleEffect, u32)>,
    /// Live particle systems that follow a zombie reanimation track.
    pub particle_tracks: Vec<ParticleTrackAttachment>,
}

/// One screen-space reanimation the intro added.
/// // ref: `LawnApp::AddReanimation` (LawnApp.cpp:2680-2695)
#[derive(Debug, Clone)]
pub struct CutsceneReanim {
    /// the pak path of the definition
    pub path: &'static str,
    /// ref: the widget position the reanimation was added at
    pub x: f32,
    pub y: f32,
    /// how many logic ticks it has been alive (the shell advances the
    /// reanimation and drops it once it holds its last frame)
    pub age: i32,
    /// ref: `Reanimation::OverrideScale` -- the title bar's flipped/stretched
    /// sprouts need it; 1.0 / 1.0 everywhere else
    pub scale_x: f32,
    pub scale_y: f32,
    /// this instance's own playback position 0..=1. The store keeps one
    /// `Reanimation` per *path*, so instances born at different ticks need
    /// their own phase; the shell writes it into the shared instance before
    /// each draw/advance.
    pub anim_time: f32,
    /// ref: `mAnimRate = 18` -- the loading-bar sprouts; 0 keeps the
    /// definition's own rate (the sod roll and the banner do)
    pub anim_rate: f32,
    /// ref: `REANIM_PLAY_ONCE_AND_HOLD` for the sprouts; the sod roll and the
    /// banner play their whole definition on the default loop
    pub loop_once_and_hold: bool,
    /// ref: `REANIM_PLAY_ONCE` -- the C++ `Reanimation` constructor's default
    /// loop type; the FINAL WAVE banner plays once and dies rather than
    /// looping. Unused by the other entries (they keep the shared instance's
    /// loop type).
    pub play_once: bool,
    /// ref: `SetFramesForLayer` (Reanimator.cpp:1061-1069) -- the named
    /// animation layer this instance plays. `None` plays the whole definition
    /// (the sod roll and the banner have no named layers).
    pub layer: Option<&'static str>,
    /// ref: `GetTrackInstanceByName(name)->mTrackColor` -- one track's colour
    /// multiply (RGBA 0..1). The lost cut scene sets the `fullscreen` track of
    /// the brain graphic to black.
    pub track_color: Option<(&'static str, [f32; 4])>,
    /// ref: `SetShakeOverride(name, amount)` (Reanimator.cpp:1113-1116) -- the
    /// named track jitters by +/- `shake_override` every update.
    pub shake_track: Option<&'static str>,
    pub shake_override: f32,
}

/// A message box the scene machine is holding open.
///
/// The C++ runs `LawnMessageBox` inline and blocks on `WaitForResult`; a scene
/// machine cannot block, so the box carries what to do with its answer.
#[derive(Debug, Clone)]
pub struct ModalDialog {
    pub dialog: pvz_ui::dialog::LawnDialog,
    /// what to do when the box closes with YES
    pub on_yes: DialogIntent,
    /// what to do when it closes with NO / cancel
    pub on_no: DialogIntent,
    /// the store step this box answers, when the store raised it
    /// // ref: `mWaitForDialog` (StoreScreen.cpp:947-1036)
    pub store_step: Option<pvz_ui::store::PendingStoreDialog>,
}

/// The follow-up a modal box runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogIntent {
    None,
    /// ref: `[REPLAY_LEVEL_HEADER]` -> rewind the adventure to level 24
    ResetAdventureForReplay,
    /// the quit confirmed: leave the app
    Quit,
    /// `FinishUserDialog(true)` -- switch to `session.pending_user`
    SwitchUser,
    /// `FinishConfirmDeleteUserDialog(true)`
    DeleteUser,
    /// `FinishRenameUserDialog(true)` -- start the rename box
    RenameUser,
    /// ref: `ZombatarWidget::MouseUp` (1423-1424) -- `DeleteCurrent`
    DeleteZombatar,
    /// the store's `answer_dialog` -- a purchase confirm or one of its notes
    StoreAnswer {
        accepted: bool,
    },
    /// ref: DIALOG_ZEN_SELL (ConstEnums.h:317) -- the zen-garden sell confirm
    ZenSale { accepted: bool },
    /// dismiss the box only
    Dismiss,
    /// ref: GameOverDialog::ButtonDepress ID_FOOTER (LawnDialog.cpp:512-516) --
    /// `EndLevel`: the same level starts again
    TryAgain,
    /// ref: the game-over box's main-menu plate (491-511) -- back to the
    /// selector with no board
    GameOverToMenu,
    /// ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:378-380) --
    /// `BOARDRESULT_RESTART` then `PreNewGame`: the same level starts again
    RestartLevel,
    /// ref: 336-338 -- `BOARDRESULT_QUIT` then `DoBackToMain`
    BackToMain,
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
            chooser: None,
            imitater_dialog: None,
            almanac: Some(pvz_ui::almanac::AlmanacDialog::new()),
            almanac_state: pvz_ui::almanac::AlmanacState::default(),
            store: None,
            store_parent: None,
            settings: pvz_core::settings::Settings::new(crate::paths::DEFAULT_REGISTRY_KEY),
            cutscene: None,
            scene: Scene::Title,
            game_mode: GameMode::GamemodeAdventure,
            level: 1,
            cheat_keys,
            trial_locked,
            scene_age: 0,
            shovel_button: pvz_core::gameplay::ShovelButtonRect::default(),
            pending_user_write: false,
            pending_music: None,
            pending_tune: None,
            tutorial_arrow: None,
            pending_sounds: Vec::new(),
            pending_stop_digger_foley: false,
            selector_hover: None,
            selector_down: None,
            selector_landed: false,
            achievements: None,
            award: None,
            pointer: (0, 0),
            mouse_down: false,
            zombatar: None,
            board_result: pvz_core::enums::BoardResult::BoardresultNone,
            zombies_won_time: 0,
            last_level_award: None,
            crazy_dave: pvz_ui::crazy_dave::CrazyDave::default(),
            app_rng: pvz_core::rng::MTRand::default(),
            dave_loop_count: 0,
            challenge: None,
            dialog: None,
            continue_dialog: None,
            user_dialog: None,
            new_user_dialog: None,
            profiles: Vec::new(),
            profile_store: None,
            pending_selector_message: false,
            pending_user: None,
            selector_new_user: false,
            cutscene_placed_zombies: false,
            cutscene_placed_lawn_items: false,
            menu_button_visible: false,
            menu_button_over: false,
            menu_button_down: false,
            menu_button_disabled: false,
            store_button_visible: false,
            store_button_over: false,
            store_button_down: false,
            store_button_disabled: false,
            zen_store_open: false,
            zen_tutorial: false,
            options_from_board: false,
            options_from_chooser: false,
            almanac_returns_to_options: false,
            pending_game_pause: None,
            pending_cancel_paused_foley: false,
            award_interlude: false,
            cutscene_reanims: Vec::new(),
            title_reanims: Vec::new(),
            zombies_won_reanim: None,
            final_wave_reanim: None,
            challenge_mallet: None,
            title_music_started: false,
            message: pvz_core::message::Message::none(),
            // ref: Board::Board (Board.cpp:184) -- mToolTip starts hidden
            board_tooltip: {
                let mut tooltip = pvz_ui::tooltip::ToolTipWidget::new();
                tooltip.visible = false;
                tooltip
            },
            // ref: GameSelector.cpp:285 -- mStartingGame = false
            starting_game: false,
            // ref: GameSelector.cpp:286 -- mStartingGameCounter = 0
            starting_game_counter: 0,
            particles: pvz_particle::ParticleHolder::new(),
            particle_attachments: Vec::new(),
            particle_tracks: Vec::new(),
            particle_defs: std::collections::HashMap::new(),
            pool_effect: pvz_ui::pool_effect::PoolEffect::new(),
        }
    }

    /// Boot from `userdata/users.dat`.
    ///
    /// ref: `LawnApp::Init` (LawnApp.cpp:1191-1201) -- load the list, take the
    /// `CurUser` the registry remembers, fall back to the first profile in map
    /// order, and leave `player` empty when there is nobody at all (which is
    /// what makes the selector ask for a new user).
    pub fn boot_with_store(self, store: crate::profile_store::ProfileStore) -> Self {
        self.boot_with_store_and_user(store, None)
    }

    /// The same boot, but honouring the `CurUser` the registry remembers.
    ///
    /// ref: `LawnApp::Init` (1193-1201) -- `CurUser` wins, and only when it
    /// names a profile that still exists does the fallback run.
    pub fn boot_with_store_and_user(
        mut self,
        mut store: crate::profile_store::ProfileStore,
        remembered: Option<&str>,
    ) -> Self {
        match store.load() {
            Ok(found) => tracing::info!(
                dir = %store.dir().display(),
                profiles = store.manager().len(),
                found,
                "profile list loaded"
            ),
            Err(err) => tracing::warn!(%err, "could not read users.dat"),
        }
        self.profiles = store.names();
        // ref: 1194-1196 -- the remembered name, if the list still has it
        let remembered = remembered.filter(|name| {
            store
                .manager()
                .profiles()
                .keys()
                .any(|k| k.as_str().eq_ignore_ascii_case(name))
        });
        self.player = match remembered {
            Some(name) => store.get_profile(name),
            // ref: 1198-1201 -- otherwise the first profile in map order
            None => store.get_any_profile(),
        };
        self.pending_selector_message = self
            .player
            .as_ref()
            .map(|p| p.needs_message_on_game_selector != 0)
            .unwrap_or(false);
        self.profile_store = Some(store);
        self.sync_selector();
        self.init_achievements_for_player();
        self
    }

    /// ref: `LawnApp::WriteCurrentUserConfig` (329-335) -- persist the current
    /// profile's details.
    pub fn persist_player(&mut self) {
        let Some(store) = self.profile_store.as_ref() else {
            return;
        };
        let Some(player) = self.player.as_ref() else {
            return;
        };
        match store.save_player(player) {
            Ok(bytes) => tracing::debug!(bytes, name = %player.name, "user record saved"),
            Err(err) => tracing::warn!(%err, "could not save the user record"),
        }
    }

    /// Move the money the board awarded this tick into the player profile.
    ///
    /// // ref: Coin::ScoreCoin (Coin.cpp:445) -- the C++ calls
    /// `mApp->mPlayerInfo->AddCoins` as each coin reaches the bank. The core
    /// cannot see the shell's profile, so the board queues the delta and the
    /// shell drains it after every board tick (and saves the profile, like
    /// the C++ `WriteCurrentUserConfig` that the level flow triggers).
    pub fn drain_board_player_coins(&mut self) {
        let amount = match self.board.as_mut() {
            Some(board) => std::mem::take(&mut board.pending_player_coins),
            None => return,
        };
        if amount == 0 {
            return;
        }
        if let Some(player) = self.player.as_mut() {
            player.add_coins(amount);
        }
        self.persist_player();
    }

    /// Move the zombies that dropped loot this tick into the almanac's reveal
    /// table. // ref: Zombie.cpp:7282 -- AlmanacPlayerDefeatedZombie
    pub fn drain_board_almanac_defeats(&mut self) {
        let Some(board) = self.board.as_mut() else {
            return;
        };
        let defeated = std::mem::take(&mut board.pending_almanac_defeats);
        for zombie in defeated {
            self.almanac_state.player_defeated_zombie(zombie);
        }
    }

    /// The current profile's id for save-file naming.
    /// // ref: `mPlayerInfo->mId` -- `GetSavedGameName(mGameMode, mId)`.
    fn profile_id(&self) -> i32 {
        self.player.as_ref().map(|p| p.id as i32).unwrap_or(0)
    }

    /// ref: LawnApp::SaveFileExists (373-380) -- whether a mid-level save for
    /// this profile's adventure exists. The intro gate reads it (GameSelector
    /// .cpp:771), so a resumed game is never mistaken for a first playthrough.
    pub fn has_saved_game(&self) -> bool {
        self.profile_store
            .as_ref()
            .map(|store| {
                store.board_save_exists(
                    pvz_core::enums::GameMode::GamemodeAdventure,
                    self.profile_id(),
                )
            })
            .unwrap_or(false)
    }

    /// ref: Board::NeedSaveGame (Board.cpp:336-345) -- a mid-level save only
    /// happens while actually playing an adventure-like mode.
    pub fn need_save_game(&self) -> bool {
        use pvz_core::enums::GameMode;
        !matches!(
            self.game_mode,
            GameMode::GamemodeChallengeIce
                | GameMode::GamemodeUpsell
                | GameMode::GamemodeIntro
                | GameMode::GamemodeChallengeZenGarden
                | GameMode::GamemodeTreeOfWisdom
        ) && self.scene == Scene::Playing
            && self.board.is_some()
    }

    /// ref: Board::TryToSaveGame (Board.cpp:316-345) -- capture the live board
    /// into the profile's `.v4` file. Called on pause and on quit; the C++
    /// writes the whole object graph, which `BoardSave::capture_from` now does.
    pub fn try_to_save_game(&mut self) {
        if !self.need_save_game() {
            return;
        }
        let Some(store) = self.profile_store.as_ref() else {
            return;
        };
        let Some(board) = self.board.as_ref() else {
            return;
        };
        let mode = self.game_mode;
        let profile_id = self.profile_id();
        match store.save_board(mode, profile_id, board) {
            Ok(bytes) => tracing::debug!(bytes, ?mode, profile = profile_id, "mid-level save"),
            Err(err) => tracing::warn!(%err, "could not save the mid-level game"),
        }
    }

    /// Enter the in-level pause menu's board pause.
    ///
    /// // ref: Board::Pause (Board.cpp:4648-4669) -- the C++ reaches it from
    /// `LawnApp::ModalOpen` (1100-1106) when the options box becomes a modal
    /// over the board. The port's scene machine cannot touch the audio endpoint
    /// or the profile store, so the state half lands here and the audible half
    /// is queued for the shell (`pending_game_pause`).
    pub fn pause_board_for_menu(&mut self) {
        // ref: Board::Pause 4665-4668 -- pausing from the options box also
        // writes the mid-level save (NeedSaveGame requires SCENE_PLAYING on
        // the C++ side; the caller is still playing here).
        self.pause_board(true);
    }

    /// ref: LawnApp::DoContinueDialog (654-660) -> AddDialog(..., true) ->
    /// ModalOpen (1100-1106) -> Board::Pause(true). The loaded-save box is a
    /// modal over the board too, so the lawn and the background tune freeze
    /// behind it. No save is written: the C++ loads before StartPlaying, where
    /// NeedSaveGame (336-345) is false.
    pub fn pause_board_for_continue_dialog(&mut self) {
        self.pause_board(false);
    }

    /// The shared state half of `Board::Pause(at thePause)` (4648-4669).
    fn pause_board(&mut self, save: bool) {
        let Some(board) = self.board.as_mut() else {
            return;
        };
        // ref: 4650-4651 -- pausing an already paused board is a no-op
        if board.base.paused {
            return;
        }
        board.base.paused = true;
        // ref: 4654-4657 -- `ShowCoinBank()` (Board.cpp default 1000) when the
        // player has coins: the bank fades in over the paused board.
        if self.player.as_ref().is_some_and(|player| player.coins > 0) {
            board.base.coin_bank_fade_count = 1000;
        }
        // ref: 4659-4663 -- the sound + music half is skipped during the level
        // intro (SCENE_LEVEL_INTRO also covers the seed chooser's menu box).
        let level_intro = self.scene == Scene::LevelIntro
            || self.scene == Scene::SeedChoosing
            || self.options_from_chooser;
        if !level_intro {
            self.pending_game_pause = Some(true);
        }
        // ref: 4665-4668 -> Board::NeedSaveGame (336-345): the save only
        // happens while the level is actually being played.
        if save {
            self.try_to_save_game();
        }
    }

    /// Leave the pause when the options box closes and the board returns.
    ///
    /// // ref: LawnApp::ModalClose (1108-1114) + KillDialog (1132-1135) --
    /// `Board::Pause(false)` restarts GamePause and GameMusicPause. A repeated
    /// resume (the box was opened over an intro where the audio never paused)
    /// is a no-op in the C++ as well.
    pub fn resume_board_from_menu(&mut self) {
        let Some(board) = self.board.as_mut() else {
            return;
        };
        if !board.base.paused {
            return;
        }
        board.base.paused = false;
        self.pending_game_pause = Some(false);
    }

    /// Drop the pause on a board that is about to be destroyed (the options
    /// box's Restart Level / Main Menu plates).
    ///
    /// // ref: NewOptionsDialog.cpp:375-376 (StopAllMusic + CancelPausedFoley)
    /// and LawnApp::DoBackToMain (585-586) -- the frozen foley must not wake
    /// for the next level, so it is cancelled and the tune stopped instead of
    /// resumed.
    pub fn abandon_paused_board(&mut self) {
        let was_paused = match self.board.as_mut() {
            Some(board) => {
                let paused = board.base.paused;
                board.base.paused = false;
                paused
            }
            None => false,
        };
        if !was_paused {
            return;
        }
        // a pause still queued in the same frame is dropped: the board is gone
        if self.pending_game_pause == Some(true) {
            self.pending_game_pause = None;
        }
        self.pending_music = Some("STOP_MUSIC");
        self.pending_cancel_paused_foley = true;
    }

    /// ref: LawnApp::TryLoadGame (382-419) + PreNewGame (337-354) -- build a
    /// fresh board, apply a saved `.v4` if one exists, and jump straight into
    /// play (the C++ shows a ContinueDialog the player clicks to resume).
    /// Returns `true` when a save was loaded.
    pub fn load_saved_game(&mut self) -> bool {
        let Some(store) = self.profile_store.as_ref() else {
            return false;
        };
        let mode = self.game_mode;
        let profile_id = self.profile_id();
        let Some(save) = store.load_board(mode, profile_id).unwrap_or_default() else {
            return false;
        };

        // ref: MakeNewBoard + Board::LoadGame (LawnApp.cpp:356-364, Board.cpp:361-363)
        let mut board = Board::new(background_for_level(save.base.level), mode);
        save.apply_to(&mut board);
        // a continued game keeps the level's own RNG seed, so a replay of the
        // same save produces the same sequence.
        board.rand = pvz_core::rng::MTRand::with_seed(board.base.board_rand_seed as u32);
        // keep the session's pending level in step with the loaded board, so
        // finishing the level advances from *this* level rather than 1.
        self.level = board.base.level;
        self.board = Some(board);
        // a loaded save jumps straight into Playing (no StartPlaying event),
        // so start its music here.
        match self.board.as_ref().and_then(start_game_music_tune) {
            Some(tune) => self.pending_tune = Some(tune),
            None => self.pending_music = Some("STOP_MUSIC"),
        }
        self.cutscene = None;
        // ref: SceneExit::IntroFinished (1549-1552) -- StartPlaying un-hides the
        // in-level menu button. A resumed game skips the intro transition, so it
        // has to do the same un-hide here or the pause button is missing.
        self.menu_button_visible = true;
        self.menu_button_disabled = false;
        self.scene = Scene::Playing;
        self.scene_age = 0;
        self.board_result = pvz_core::enums::BoardResult::BoardresultNone;
        // ref: LawnApp::TryLoadGame (393-397) -- a loaded save raises the
        // "continue your game?" box; the C++ leaves mGameScene alone so the
        // saved lawn paints behind it while the board does not tick. The port
        // freezes the playing tick for as long as the box is up.
        self.open_continue_dialog();
        tracing::debug!(?mode, profile = profile_id, "loaded mid-level save");
        true
    }

    /// ref: `LawnApp::DoContinueDialog` (654-660) -- build and centre the box.
    pub fn open_continue_dialog(&mut self) {
        if self.continue_dialog.is_some() {
            return;
        }
        // ref: ContinueDialog.cpp:40 -- `IsAdventureMode()` picks the wording
        let prompt = if self.game_mode == pvz_core::enums::GameMode::GamemodeAdventure {
            pvz_ui::dialog::ContinuePrompt::Adventure
        } else {
            pvz_ui::dialog::ContinuePrompt::Other
        };
        self.continue_dialog = Some(pvz_ui::dialog::ContinueDialog::new(prompt));
        // ref: AddDialog(DIALOG_CONTINUE, modal) -> ModalOpen (LawnApp.cpp:1100)
        // -> Board::Pause(true): the box freezes the board and the tune the
        // same way the in-level options box does, and Continue/Quit wake them
        // (Board::Pause(false) when the modal closes).
        self.pause_board_for_continue_dialog();
    }

    /// Answer the continue box. // ref: `ContinueDialog::ButtonDepress` (155-214)
    pub fn resolve_continue(&mut self, answer: pvz_ui::dialog::ContinueAnswer) {
        use pvz_ui::dialog::ContinueAnswer;
        match answer {
            ContinueAnswer::Pending => {}
            // ref: 157-161 -- RestartLoopingSounds(), then the box closes and
            // the saved level carries on
            ContinueAnswer::Continue => {
                self.continue_dialog = None;
                // the C++ re-starts the rain and every zombie's groaning loop;
                // the port's audio graph is driven from the board, so the
                // next tick's sounds resume on their own
                // ref: ContinueDialog::RestartLoopingSounds (137-153) -- the
                // rain loop restarts for the stormy night / raining seeds levels.
                if self.board.as_ref().is_some_and(|board| {
                    board.is_stormy_night_level()
                        || board.game_mode
                            == pvz_core::enums::GameMode::GamemodeChallengeRainingSeeds
                }) {
                    self.pending_sounds.push("FOLEY_RAIN");
                }
                tracing::debug!("continue: looping sounds restarted");
                self.scene = Scene::Playing;
                // ref: KillDialog(DIALOG_CONTINUE) -> ModalClose (1108-1114) ->
                // Board::Pause(false): the board and the background tune come
                // back where the continue box froze them.
                self.resume_board_from_menu();
            }
            // ref: 162-190 -- DIALOG_RESTARTCONFIRM stacks on top of the box
            ContinueAnswer::NewGame => self.open_continue_restart_confirm(),
            // ref: 191-202 -- BOARDRESULT_QUIT then the mode screen
            ContinueAnswer::Quit => {
                self.continue_dialog = None;
                // ref: 191-202 -- KillDialog then ShowGameSelector: the board
                // is thrown away, so drop the frozen foley and the tune instead
                // of waking them for the selector.
                self.abandon_paused_board();
                self.board_result = pvz_core::enums::BoardResult::BoardresultQuit;
                self.persist_player();
                self.board = None;
                self.cutscene = None;
                self.scene = Scene::Selector;
                self.scene_age = 0;
                self.sync_selector();
            }
        }
    }

    /// ref: `ContinueDialog::ButtonDepress` (162-190) -- the confirm that
    /// guards the restart / new-game plate. Adventure asks the level text,
    /// every other mode the new-game text (166-189).
    pub fn open_continue_restart_confirm(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let adventure = self.game_mode == pvz_core::enums::GameMode::GamemodeAdventure;
        let (header, body, label) = if adventure {
            (
                "[RESTART_LEVEL_HEADER]",
                "[RESTART_LEVEL_BODY]",
                "[RESTART_BUTTON]",
            )
        } else {
            ("[NEW_GAME_HEADER]", "[NEW_GAME]", "[NEW_GAME_BUTTON]")
        };
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            CONFIRM_RESTART_DIALOG_ID,
            header,
            body,
            "",
            pvz_ui::dialog::ButtonMode::OkCancel,
        );
        dialog.button_labels = Some((
            label.to_string(),
            Some("[DIALOG_BUTTON_CANCEL]".to_string()),
        ));
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::RestartLevel,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: KillBoard (LawnApp.cpp:258-268) / PreNewGame (349-352) -- a won, lost,
    /// restarted or fresh level erases the mid-level save.
    pub fn delete_saved_game(&mut self) {
        let Some(store) = self.profile_store.as_ref() else {
            return;
        };
        store.delete_board_save(self.game_mode, self.profile_id());
    }

    /// Open the selector's HELP note.
    ///
    /// // ref: `GameSelector::ButtonDepress` GameSelector_Help (1217-1220) --
    /// `ShowAwardScreen(AWARD_HELP_ZOMBIENOTE, false)`. The C++ builds an
    /// `AwardScreen` whose ctor picks the paper-note resources, stops the music
    /// and plays `FOLEY_PAPER`; the port builds the same screen and lets the
    /// draw/tick paths drive it.
    pub fn open_help_note(&mut self) {
        let level = self.player.as_ref().map(|p| p.level).unwrap_or(1);
        let finished = self
            .player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false);
        self.award = Some(pvz_ui::award::AwardScreen::new(
            pvz_core::enums::AwardType::AwardHelpZombienote,
            level,
            finished,
        ));
        self.scene = Scene::Overlay(OverlayKind::Help);
        self.scene_age = 0;
        // ref: 245-250 -- a paper note stops every tune and plays FOLEY_PAPER;
        // the caller (`selector_button_clicked`) emits those SceneEvents.
    }

    /// ref: GameSelector::SyncProfile -- rebuild the selector after a
    /// profile-affecting change (purchase, adventure finish, user switch).
    pub fn sync_selector(&mut self) {
        // ref: GameSelector::SyncProfile (GameSelector.cpp:539) -- every profile
        // sync re-inits the almanac's kill table (gZombieDefeated)
        self.almanac_state.init_for_player();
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

    /// ref: `ReportAchievement::AchievementInitForPlayer` (AchievementsScreen.cpp:
    /// 244-274) -- the five achievements that can be derived from the profile
    /// alone. The C++ runs it from the selector's profile sync (GameSelector.cpp:
    /// 541); the port calls it whenever a profile becomes active.
    pub fn init_achievements_for_player(&mut self) {
        let facts = self.achievement_facts();
        let Some(player) = self.player.as_mut() else {
            return;
        };
        pvz_ui::achievements::init_for_player(&mut player.earned_achievements, &facts);
    }

    /// ref: the profile facts `AchievementInitForPlayer` reads (244-274).
    fn achievement_facts(&self) -> pvz_ui::achievements::AchievementFacts {
        let finished_adventure = self
            .player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false);
        let can_spawn_yetis = {
            let player = self.player.as_ref();
            pvz_ui::almanac::AlmanacContext::has_finished_adventure(self)
                && player
                    .map(|p| {
                        p.finished_adventure >= 2
                            || p.level
                                >= pvz_core::zombie_defs::zombie_def(
                                    pvz_core::enums::ZombieType::ZombieYeti,
                                )
                                .map(|d| d.starting_level)
                                .unwrap_or(99)
                    })
                    .unwrap_or(false)
        };
        pvz_ui::achievements::AchievementFacts {
            finished_adventure,
            // ref: EarnedGoldTrophy (LawnApp.cpp:3094-3097) -- adventure done
            // and every one of the 48 trophies earned
            earned_gold_trophy: {
                let cf = self.challenge_facts();
                finished_adventure
                    && 48
                        - cf.num_trophies(pvz_core::enums::ChallengePage::ChallengePageSurvival)
                        - cf.num_trophies(pvz_core::enums::ChallengePage::ChallengePageChallenge)
                        - cf.num_trophies(pvz_core::enums::ChallengePage::ChallengePagePuzzle)
                        <= 0
            },
            can_spawn_yetis,
            // ref: mChallengeRecords[GAMEMODE_TREE_OF_WISDOM - SURVIVAL_1]
            tree_size: self
                .player
                .as_ref()
                .and_then(|p| {
                    pvz_core::challenge_defs::challenge_index(
                        pvz_core::enums::GameMode::GamemodeTreeOfWisdom,
                    )
                    .map(|i| p.challenge_records[i] as i32)
                })
                .unwrap_or(0),
            // ref: HasSeedType(SEED_GATLINGPEA) .. HasSeedType(SEED_IMITATER)
            has_all_shop_seeds: {
                use pvz_core::enums::SeedType;
                (SeedType::SeedGatlingpea as i32..=SeedType::SeedImitater as i32).all(|seed| {
                    pvz_core::enums::SeedType::try_from(seed)
                        .map(|s| self.seed_is_unlocked(s))
                        .unwrap_or(false)
                })
            },
        }
    }

    /// ref: LawnApp::PreNewGame (337-354) -- build the board + cutscene for
    /// the pending mode/level.
    ///
    /// `look_for_saved_game` is the C++'s `theLookForSavedGame`: only the
    /// selector's adventure door passes `true` (GameSelector.cpp:790); a
    /// restart, a next level after the award note and the other doors all pass
    /// `false` and must build the level fresh.
    pub fn pre_new_game_with(&mut self, look_for_saved_game: bool) {
        // ref: Board::DisposeBoard 247-248 -- leaving a zen board applies its
        // pending tools and copies the garden's profile half back
        self.leave_zen_board();
        self.zen_tutorial = false;
        if look_for_saved_game && self.load_saved_game() {
            return;
        }
        // ref: KillBoard (LawnApp.cpp:258-268) -- a new board takes the
        // previous one's chooser with it
        self.chooser = None;
        // ref: AttachmentDie -- the previous board's attached systems (the award
        // coin's bounce arrow and glow) die with the objects they hung off
        self.clear_particle_attachments();
        // the lost cut scene's brain graphic is screen-space (no board owns it)
        self.zombies_won_reanim = None;
        self.final_wave_reanim = None;
        self.challenge_mallet = None;
        self.imitater_dialog = None;
        self.options_from_chooser = false;
        // ref: the level -> background map (LawnApp.cpp:2076-2155 maps
        // level -> background; the board's own copy rides in base.background)
        let background = background_for_level(self.level);
        let mut board = Board::new(background, self.game_mode);
        board.base.level = self.level;
        // ref: mApp->mZenGarden profile reads (ZenGarden.cpp) -- the runtime
        // copies the potted plants / purchases / snail flags when the garden
        // opens; the clock is the wall clock at that moment (286-290)
        if self.game_mode == GameMode::GamemodeChallengeZenGarden {
            if let Some(player) = self.player.as_ref() {
                board.zen.load_from_player(player);
            }
            board.zen.clock = zen_wall_clock();
        }
        // ref: Board::InitLevel (1329) -- `mPrevBoardResult = mApp->mBoardResult`.
        // The intro reads it (CutScene.cpp:750-753): a level entered after a
        // loss or a restart plays the shortened restart prologue. The port
        // always passed `is_restart: false`, so Restart Level replayed the
        // full first-time opening.
        board.base.prev_board_result = self.board_result;

        // ref: Board::InitLevel (Board.cpp:1323-1525) -- the lawn, the sun
        // meter, the seed bank and the wave plan all come from here. Without
        // it the board would have no waves and no packets, which is exactly
        // the "only a picture of the lawn" state this batch fixes.
        let first_time = self
            .player
            .as_ref()
            .map(|p| p.finished_adventure == 0)
            .unwrap_or(true);
        // ref: the two profile facts the loot roll reads (Board.cpp:9123,
        // 9156) ride on the board so an entity update never needs the app
        board.finished_adventure = !first_time;
        board.packet_upgrades = self.packet_upgrades();
        let seeds_available = self
            .player
            .as_ref()
            .map(|p| Board::seeds_available(p.level.max(1), p.finished_adventure > 0))
            .unwrap_or_else(|| Board::seeds_available(self.level, false));
        // ref: mPurchases[STORE_ITEM_PACKET_UPGRADE] -- 21, not the compact
        // plant index 6 (which is STORE_ITEM_PLANT_SPIKEROCK). Reading 6 here
        // kept the bank at 6 slots no matter how many extra slots were bought.
        let packet_upgrades = self.packet_upgrades();
        let is_whack = self.game_mode == GameMode::GamemodeChallengeWhackAZombie
            || (self.game_mode == GameMode::GamemodeAdventure && self.level == 15);
        let is_scary = (GameMode::GamemodeScaryPotter1 as i32
            ..=GameMode::GamemodeScaryPotterEndless as i32)
            .contains(&(self.game_mode as i32))
            || (self.game_mode == GameMode::GamemodeAdventure && self.level == 35);
        let is_izombie = (GameMode::GamemodePuzzleIZombie1 as i32
            ..=GameMode::GamemodePuzzleIZombieEndless as i32)
            .contains(&(self.game_mode as i32));
        // ref: LawnApp::IsAdventureMode (LawnApp.cpp:1975-1978) -- the opening
        // cinematic's GAMEMODE_INTRO is *not* an adventure mode, so its board
        // skips the first-time dirt, takes the GetNumSeedsInBank fill branch and
        // keeps the pool row table that PickBackground gives the intro.
        let adventure_mode = self.game_mode == GameMode::GamemodeAdventure;
        // ref: LawnApp::CanSpawnYetis (LawnApp.cpp:2414-2418) -- the profile's
        // adventure progress gates the 4-10 Yeti (its starting level is 40).
        let can_spawn_yetis = pvz_ui::almanac::AlmanacContext::can_spawn_yetis(&*self);
        pvz_core::level_init::init_level(
            &mut board,
            &pvz_core::level_init::InitLevelFacts {
                mode: self.game_mode,
                level: self.level,
                first_time_adventure: first_time,
                adventure_mode,
                is_izombie,
                is_scary_potter: is_scary,
                is_whack_a_zombie: is_whack,
                packet_upgrades,
                seeds_available,
                can_spawn_yetis,
                // ref: Board::GetLevelRandSeed (Board.cpp:772) -- mPlayerInfo->mId
                player_id: self.player.as_ref().map(|p| p.id as i32).unwrap_or(0),
            },
        );
        let finished = !first_time;
        // ref: Board::InitLevel (Board.cpp:1524) -- `mChallenge->InitLevel()`
        // runs right after the lawn, the seed bank and the wave plan, and it
        // is what plants the level-5 tutorial peashooters, seeds the final
        // boss belt and fills the conveyor modes. The port computed these
        // effects but never applied them, so an adventure 1-5 board came up
        // with an empty lawn and an empty belt.
        let challenge_effects = pvz_core::challenge::challenge_init_level(&board, finished);
        let shell_effects =
            pvz_core::challenge::apply_board_effects(&mut board, &challenge_effects);
        // ref: CutScene.cpp:750-753 -- a lost or restarted board gets the short
        // restart prologue instead of the full level intro.
        let is_restart = matches!(
            self.board_result,
            pvz_core::enums::BoardResult::BoardresultLost
                | pvz_core::enums::BoardResult::BoardresultRestart
        );
        let facts = IntroFacts {
            board: &board,
            finished_adventure: finished,
            level: self.level,
            survival_stage: 0,
            is_restart,
            packet_upgrade_ready: false,
            second_packet_upgrade_ready: false,
            tree_food_owned: false,
        };
        let durations = compute_durations(&facts);
        // ref: CutScene::StartLevelIntro (825-830) -- only the upsell mode
        // starts with the board hidden; the opening film keeps it running.
        board.upsell_hide_board = durations.upsell_hide_board;
        // ref: Board::BoardInitialize -- the mowers spawn with the board.
        // Ref: LawnMower::LawnMowerInitialize (LawnMower.cpp:52-55) and
        // Board::InitLawnMowers (1595) -- the store purchases decide whether
        // the roof and pool rows get their cleaners.
        let (roof_cleaner, pool_cleaner) = self
            .player
            .as_ref()
            .map(|p| {
                (
                    p.purchases[pvz_core::enums::StoreItem::StoreItemRoofCleaner as usize] > 0,
                    p.purchases[pvz_core::enums::StoreItem::StoreItemPoolCleaner as usize] > 0,
                )
            })
            .unwrap_or((false, false));
        board.init_lawn_mowers(roof_cleaner, pool_cleaner);
        // ref: CutScene::StartLevelIntro (685-706, 876) -- the bank starts one
        // bank height above the screen, and a scrolled-left level starts the
        // board at BOARD_OFFSET. Without these the first intro tick would have
        // to guess, and the very first frame showed the lawn already in place.
        board.seed_bank.x = pvz_core::constants::SEED_BANK_OFFSET_X;
        board.seed_bank.y = -pvz_core::seed_bank::SEED_BANK_HEIGHT;
        board.seed_bank.cut_scene_darken = 255;
        board.offset_x = if pvz_core::cutscene::is_scrolled_left_at_start(&board, 0) {
            pvz_core::cutscene::BOARD_OFFSET
        } else {
            0
        };
        board.offset_y = 0;
        // ref: CutScene::StartLevelIntro (686-690) -- the intro hides the menu
        // plate and clears the shovel until the opening finishes
        self.menu_button_visible = false;
        self.menu_button_disabled = false;
        // ref: CutScene::StartLevelIntro (690 / 772-784) -- the intro clears
        // `mShowShovel` first, then a wall-nut bowling level puts it straight
        // back: the player can dig the three tutorial peashooters away during
        // the intro, so the shovel has to be on screen from the first frame.
        // A repeat visit also gets the foul line early (781), because its
        // pitch is the 2411 "we're going bowling" one rather than the tutorial.
        let bowling = board.is_wallnut_bowling_level() && board.is_adventure_mode();
        board.base.show_shovel = bowling;
        if bowling && !first_time {
            board.challenge.show_bowling_line = true;
        }
        // ref: CutScene::StartLevelIntro (928-951) -- the intro picks its own
        // tune (the cinematic plays PoolWateryGraves, Dave levels the title
        // theme, the rest ChooseYourSeeds; final boss / upsell stop all music).
        let intro_music = pvz_core::cutscene::intro_music(&board, durations.crazy_dave_time);
        self.board = Some(board);
        self.cutscene = Some(Cutscene::new(durations));
        // ref: Challenge::InitLevel (125-130) -- the stormy night / raining
        // seeds foley (FOLEY_RAIN) is a shell effect; the board is in place now,
        // so it can be played like the other init events.
        for effect in shell_effects {
            if let pvz_core::challenge::ChallengeEffect::Foley(name) = effect {
                self.pending_sounds.push(name);
            }
        }
        // ref: CutScene::StartLevelIntro (878-882) -- a cancelling intro returns
        // before the house name (890-926) and the intro music (928-951) are set
        let cancel_intro_at_start = durations.cancel_intro;
        // ref: CutScene::StartLevelIntro (890-926) -- the fresh level
        // announces whose house the player is defending for its first seconds.
        if !cancel_intro_at_start {
            self.show_house_name();
        }
        // ref: the per-level intro -- `cutscene_placed_*` are per-cutscene
        // one-shots (PlaceStreetZombies / PlaceLawnItems), so a new level has
        // to place its street zombies and lawn items afresh. They were never
        // reset here, so from the second level on the street stayed empty.
        self.cutscene_placed_zombies = false;
        self.cutscene_placed_lawn_items = false;
        // ref: CutScene::UpdateIntro (2236-2239) -- the cinematic's own board
        // is NOT built here: LoadIntroBoard fires at mCutsceneTime == 10 in
        // `tick_intro`, planting the garden and pre-updating 100 ticks there.
        // Until then the board is empty and the black screen covers it.
        self.scene = Scene::LevelIntro;
        self.scene_age = 0;
        // ref: CutScene::StartLevelIntro (928-951) -- apply the intro music.
        // A cancelled intro returns before this block, leaving the previous
        // music alone.
        if !cancel_intro_at_start {
            match intro_music {
                pvz_core::cutscene::IntroMusic::StopAll => {
                    self.pending_music = Some("STOP_MUSIC");
                }
                pvz_core::cutscene::IntroMusic::ZenGarden => {
                    self.pending_tune = Some(MusicTune::ZenGarden);
                }
                pvz_core::cutscene::IntroMusic::PoolWateryGraves => {
                    self.pending_tune = Some(MusicTune::PoolWateryGraves);
                }
                pvz_core::cutscene::IntroMusic::CrazyDaveTheme => {
                    self.pending_tune = Some(MusicTune::TitleCrazyDaveMainTheme);
                }
                pvz_core::cutscene::IntroMusic::ChooseYourSeeds => {
                    self.pending_tune = Some(MusicTune::ChooseYourSeeds);
                }
            }
        }
        // ref: LawnApp::NewGame (430) / EndLevel (577) -- the result is cleared
        // once the fresh board has recorded it in `mPrevBoardResult`.
        self.board_result = pvz_core::enums::BoardResult::BoardresultNone;
        // ref: CutScene::StartLevelIntro (878-882) -- a non-scrolling intro with
        // no Dave pitch cancels itself right away (bowling, scary potter,
        // izombie, whack, squirrel, ice, zen ...)
        if cancel_intro_at_start {
            self.cancel_intro(None);
        }
    }

    /// ref: `CutScene::StartLevelIntro` (890-926) -- the house-name advice.
    ///
    /// The C++ picks a localized template, substitutes the profile name into
    /// `{PLAYER}` and hands it to `DisplayAdvice(..., MESSAGE_STYLE_HOUSE_NAME)`,
    /// which the widget shows for 250 ticks at the bottom of the lawn. The port
    /// keeps the untranslated key in the advice line; the draw path translates
    /// it and substitutes the name, because the session owns no string table.
    fn show_house_name(&mut self) {
        use pvz_core::cutscene::HouseName;
        let Some(board) = self.board.as_ref() else {
            return;
        };
        let Some(cutscene) = self.cutscene.as_ref() else {
            return;
        };
        let key = match pvz_core::cutscene::house_name(board, cutscene.durations.crazy_dave_time) {
            HouseName::PlayersHouse => "[PLAYERS_HOUSE]",
            HouseName::PlayersBackyard => "[PLAYERS_BACKYARD]",
            HouseName::PlayersRoof => "[PLAYERS_ROOF]",
            // ref: 893-895 / 916-919 -- survival and the challenge modes show
            // their own name instead of the house
            HouseName::ChallengeName => {
                let def = pvz_core::challenge_defs::challenge_index(board.game_mode)
                    .and_then(pvz_core::challenge_defs::challenge_definition);
                match def {
                    Some(def) => def.name,
                    None => return,
                }
            }
            // ref: 911-914 -- the C++ asserts and leaves the message empty
            HouseName::None => return,
        };
        if key.is_empty() {
            return;
        }
        self.message
            .set(key, pvz_core::enums::MessageStyle::MessageStyleHouseName);
    }


    /// ref: CutScene::CancelIntro (CutScene.cpp:959-1040) -- the skipped
    /// intro. `strings` is only used by `SkipDaveDialog`; the automatic
    /// non-scrolling cancel happens before any Dave pitch exists and passes
    /// `None`.
    pub fn cancel_intro(&mut self, strings: Option<&pvz_asset::StringTable>) {
        let Some(cutscene) = self.cutscene.as_ref() else {
            return;
        };
        let Some(board) = self.board.as_ref() else {
            return;
        };
        let finished = self.has_finished_adventure();
        let durations = cutscene.durations;
        let facts = pvz_core::cutscene::CancelIntroFacts {
            non_scrolling: pvz_core::cutscene::is_non_scrolling_cutscene(board),
            choose_seeds_on_current_level: board.choose_seeds_on_current_level(finished),
            stormy_night: board.is_stormy_night_level(),
            final_boss: board.is_final_boss_level(),
            challenge_without_seed_bank: board.is_challenge_without_seed_bank(),
            level: board.base.level,
            fog_blown_countdown: board.base.fog_blown_countdown,
            zen_water_tutorial: board.base.tutorial_state
                == pvz_core::enums::TutorialState::TutorialZenGardenPickupWater,
        };
        let (time, effects) =
            pvz_core::cutscene::cancel_intro(cutscene.cutscene_time, &durations, &facts);
        let dave_start = durations.crazy_dave_dialog_start;
        if let Some(cutscene) = self.cutscene.as_mut() {
            cutscene.cutscene_time = time;
        }
        for effect in effects {
            match effect {
                pvz_core::cutscene::CancelIntroEffect::PreloadAndPlaceZombies => {
                    // ref: 961-962 -- PreloadResources + PlaceStreetZombies
                    if let Some(cutscene) = self.cutscene.as_mut() {
                        cutscene.preloaded = true;
                        cutscene.placed_zombies = true;
                    }
                    if !self.cutscene_placed_zombies {
                        if let Some(board) = self.board.as_mut() {
                            place_intro_zombies(board, false, &mut Vec::new());
                        }
                        self.cutscene_placed_zombies = true;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::BoardScrollRight => {
                    // ref: 968 -- mBoard->Move(mApp->mWidth - BOARD_IMAGE_WIDTH_OFFSET)
                    if let Some(board) = self.board.as_mut() {
                        board.offset_x = pvz_core::constants::BOARD_WIDTH
                            - pvz_core::constants::BOARD_IMAGE_WIDTH_OFFSET;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::ClearHouseNameAdvice => {
                    // ref: 970-973 -- only the house-name style is cleared
                    if self.message.style
                        == pvz_core::enums::MessageStyle::MessageStyleHouseName
                    {
                        self.message.clear();
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::SkipDaveDialog => {
                    // ref: 975-986 -- the C++ applies it only when a pitch exists
                    if dave_start != -1 {
                        self.skip_dave_pitch(dave_start, strings);
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::KillLevel5TutorialPlants => {
                    // ref: 988-997 -- every live plant dies and the bowling line
                    // turns on
                    if let Some(board) = self.board.as_mut() {
                        let ids: Vec<_> = board
                            .plants
                            .iter()
                            .filter(|(_, plant)| !plant.dead)
                            .map(|(id, _)| id)
                            .collect();
                        for id in ids {
                            if let Some(mut plant) = board.plants.get_at(id.index()).cloned() {
                                plant.die(board);
                                if let Some(slot) = board.plants.get_at_mut(id.index()) {
                                    *slot = plant;
                                }
                            }
                        }
                        board.challenge.show_bowling_line = true;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::CrazyDaveDie => {
                    // ref: 999
                    self.crazy_dave.die();
                    self.crazy_dave.message_index = -1;
                    if let Some(cutscene) = self.cutscene.as_mut() {
                        cutscene.crazy_dave_message_index = -1;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::PlaceLawnItems => {
                    // ref: 1006 -- PlaceLawnItems (mowers already initialised at
                    // board build; the free pots and the rake are the live parts)
                    let survival_repick = self
                        .board
                        .as_ref()
                        .map(|board| {
                            pvz_core::cutscene::is_survival_repick(
                                board.is_survival_mode(),
                                board.challenge.survival_stage,
                                true,
                            )
                        })
                        .unwrap_or(false);
                    if !survival_repick {
                        let rake_slot = pvz_core::enums::StoreItem::StoreItemRake as usize;
                        let mut rake_purchase = self
                            .player
                            .as_ref()
                            .map(|player| player.purchases[rake_slot])
                            .unwrap_or(0);
                        if let Some(board) = self.board.as_mut() {
                            pvz_core::cutscene::add_flower_pots(board);
                            pvz_core::cutscene::place_rake(board, &mut rake_purchase);
                        }
                        if let Some(player) = self.player.as_mut() {
                            player.purchases[rake_slot] = rake_purchase;
                        }
                    }
                    self.cutscene_placed_lawn_items = true;
                    if let Some(cutscene) = self.cutscene.as_mut() {
                        cutscene.placed_lawn_items = true;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::ResetStormCounter => {
                    // ref: 1007-1010
                    if let Some(board) = self.board.as_mut() {
                        board.challenge.challenge_state_counter = 0;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::PlayBossEnter => {
                    // ref: 1011-1014 -- Challenge::PlayBossEnter: AddZombie(ZOMBIE_BOSS)
                    if let Some(board) = self.board.as_mut() {
                        pvz_core::gameplay::add_zombie(
                            board,
                            pvz_core::enums::ZombieType::ZombieBoss,
                            0,
                        );
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::SeedBankToEndPosition => {
                    // ref: 1015-1018
                    if let Some(board) = self.board.as_mut() {
                        board.seed_bank.x = pvz_core::constants::SEED_BANK_OFFSET_X_END;
                        board.seed_bank.y = 0;
                        board.seed_bank.cut_scene_darken = 128;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::EnableGraveStones => {
                    // ref: 1020
                    if let Some(board) = self.board.as_mut() {
                        board.base.enable_gravestones = true;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::ShowShovel => {
                    // ref: 1021 -> ShowShovel (1326-1342)
                    let show = self
                        .board
                        .as_ref()
                        .map(|board| {
                            pvz_core::cutscene::should_show_shovel(
                                board.game_mode,
                                board.is_whack_a_zombie_level(),
                                board.is_wallnut_bowling_level(),
                                board.is_izombie_level(),
                                board.is_first_time_adventure_mode(finished),
                                board.base.level,
                            )
                        })
                        .unwrap_or(false);
                    if show {
                        if let Some(board) = self.board.as_mut() {
                            board.base.show_shovel = true;
                        }
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::StartGameMusic => {
                    // ref: 1023-1026 -- final boss starts the game music
                    match self.board.as_ref().and_then(start_game_music_tune) {
                        Some(tune) => self.pending_tune = Some(tune),
                        None => self.pending_music = Some("STOP_MUSIC"),
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::ClearFog => {
                    // ref: 1028-1032
                    if let Some(board) = self.board.as_mut() {
                        board.base.fog_blown_countdown = 0;
                        board.base.fog_offset = 0.0;
                    }
                }
                pvz_core::cutscene::CancelIntroEffect::ShowMenuButton => {
                    // ref: 1034-1037 -- mBtnNoDraw = false
                    self.menu_button_visible = true;
                }
                pvz_core::cutscene::CancelIntroEffect::StopDiggerFoley => {
                    // ref: 1038
                    self.pending_stop_digger_foley = true;
                }
            }
        }
    }

    /// ref: CutScene::CancelIntro (975-986) -- the whole pitch is walked
    /// through AdvanceCrazyDaveDialog(true); the shell supplies the string
    /// table because the core only sees its abstract Dave trait.
    fn skip_dave_pitch(&mut self, start: i32, strings: Option<&pvz_asset::StringTable>) {
        let Some(strings) = strings else {
            // The automatic non-scrolling cancel never has a pitch
            // (dialog_start == -1), so only the cheat path reaches here, and
            // that always comes from the shell with the table.
            self.crazy_dave.message_index = -1;
            return;
        };
        if self.crazy_dave.state == pvz_core::enums::CrazyDaveState::CrazyDaveOff {
            self.crazy_dave_enter();
        }
        {
            let mut shell = DaveShell {
                session: self,
                strings,
            };
            pvz_core::cutscene::CutsceneDave::set_crazy_dave_message_index(&mut shell, start);
        }
        let mut guard = 0;
        while self.crazy_dave.message_index != -1 && guard < 1000 {
            let mut events = Vec::new();
            let mut shell = DaveShell {
                session: self,
                strings,
            };
            pvz_core::cutscene::advance_crazy_dave_dialog(&mut shell, true, &mut events);
            guard += 1;
        }
    }

    /// The plain `PreNewGame(mode, false)` -- always a fresh board.
    pub fn pre_new_game(&mut self) {
        self.pre_new_game_with(false);
    }

    /// True while the running board is the zen garden.
    pub fn zen_active(&self) -> bool {
        self.board
            .as_ref()
            .is_some_and(|b| b.game_mode == GameMode::GamemodeChallengeZenGarden)
    }

    /// ref: ZenGarden::LeaveGarden (2426-2460) + the profile write-back --
    /// run before a zen board is torn down (Board::DisposeBoard 247-248).
    pub fn leave_zen_board(&mut self) {
        let Some(board) = self.board.as_mut() else {
            return;
        };
        if board.game_mode != GameMode::GamemodeChallengeZenGarden {
            return;
        }
        pvz_core::zen_runtime::zen_leave_garden(board);
        if let Some(player) = self.player.as_mut() {
            board.zen.save_to_player(player);
        }
        self.pending_user_write = true;
    }

    /// ref: ZenGarden::SetupForZenTutorial (2398-2408) -- Dave enters with line
    /// 2100 and the menu / store plates hide for the lesson.
    pub fn setup_for_zen_tutorial(&mut self, events: &mut Vec<SceneEvent>) {
        self.zen_tutorial = true;
        self.menu_button_visible = false;
        self.menu_button_disabled = true;
        self.store_button_visible = false;
        self.store_button_disabled = true;
        self.crazy_dave_enter();
        events.push(SceneEvent::DaveTalk(2100));
    }

    /// ref: ZenGarden::OpenStore (2365-2396) -- LeaveGarden, then the store's
    /// zen page; the tutorial visit hands out five fertilizers.
    pub fn open_zen_store(&mut self) {
        let mut bonus_fertilizer = false;
        if let Some(board) = self.board.as_mut() {
            if board.game_mode == GameMode::GamemodeChallengeZenGarden {
                pvz_core::zen_runtime::zen_leave_garden(board);
                bonus_fertilizer = board.base.tutorial_state
                    == pvz_core::enums::TutorialState::TutorialZenGardenVisitStore;
                if let Some(player) = self.player.as_mut() {
                    board.zen.save_to_player(player);
                }
            }
        }
        if bonus_fertilizer {
            if let Some(player) = self.player.as_mut() {
                let idx = pvz_core::enums::StoreItem::StoreItemFertilizer as usize;
                if idx < player.purchases.len() {
                    player.purchases[idx] = pvz_core::save::player::PURCHASE_COUNT_OFFSET + 5;
                }
            }
            if let Some(board) = self.board.as_mut() {
                if let Some(player) = self.player.as_ref() {
                    board.zen.purchases = player.purchases;
                }
            }
        }
        self.zen_store_open = true;
        self.store_parent = Some(Scene::Playing);
        let mut screen = pvz_ui::store::StoreScreen::new(self, pvz_ui::store::StoreIntro::None);
        screen.page = pvz_core::enums::StorePages::StorePageZen1;
        self.store = Some(screen);
        self.scene = Scene::Overlay(OverlayKind::Store);
        self.scene_age = 0;
    }

    /// ref: ZenGarden::OpenStore (2383-2395) -- the store closed: reload the
    /// clock, adopt the purchases just made, advance the tutorial and put
    /// Stinky back down.
    pub fn after_zen_store_closed(&mut self) {
        if !self.zen_store_open {
            return;
        }
        self.zen_store_open = false;
        let purchases = self.player.as_ref().map(|p| p.purchases);
        let Some(board) = self.board.as_mut() else {
            return;
        };
        if board.game_mode != GameMode::GamemodeChallengeZenGarden {
            return;
        }
        board.zen.clock = zen_wall_clock();
        if let Some(purchases) = purchases {
            board.zen.purchases = purchases;
        }
        if board.base.tutorial_state == pvz_core::enums::TutorialState::TutorialZenGardenVisitStore
        {
            board
                .zen
                .pending_advice
                .push("[ADVICE_ZEN_GARDEN_FERTILIZE]");
            board.base.tutorial_state =
                pvz_core::enums::TutorialState::TutorialZenGardenFertilizePlants;
        }
        let clock = board.zen.clock;
        pvz_core::zen_garden::add_stinky(board, clock);
        self.pending_tune = Some(MusicTune::ZenGarden);
    }

    /// ref: Board::Update (5693-5736) for the zen board -- the garden runtime
    /// ticks inside Board::update; the ordinary gameplay half (sun, waves,
    /// seed bank, tutorial, level end) is not part of this mode.
    pub fn tick_zen(&mut self, events: &mut Vec<SceneEvent>) {
        self.message.update();
        let loop_count = self.dave_loop_count;
        let mut rand = |min: i32, max: i32| {
            let span = (max - min).max(1);
            min + (self.scene_age * 37) % span
        };
        self.crazy_dave.update(loop_count, &mut rand);
        let mut advice: Vec<&'static str> = Vec::new();
        let mut tutorial_done = false;
        let mut visit_store = false;
        // ref: LawnApp::PlayFoley (LawnApp.cpp:1952-1958) -- the board's queued
        // sound requests are dropped while mMuteSoundsForCutscene is up
        let muted = board_sounds_muted(self.cutscene.as_ref());
        if let Some(board) = self.board.as_mut() {
            board.zen.clock = zen_wall_clock();
            board.zen.store_open = false;
            board.zen.dave_message_index = self.crazy_dave.message_index;
            board.update(true);
            if muted {
                board.pending_sounds.clear();
            } else {
                for sound in board.pending_sounds.drain(..) {
                    events.push(SceneEvent::Sound(sound));
                }
            }
            advice = std::mem::take(&mut board.zen.pending_advice);
            tutorial_done = board.base.tutorial_state
                == pvz_core::enums::TutorialState::TutorialZenGardenCompleted;
            visit_store = board.base.tutorial_state
                == pvz_core::enums::TutorialState::TutorialZenGardenVisitStore;
        }
        if tutorial_done && !self.menu_button_visible {
            // ref: ZenGarden::DoFeedingTool 1075-1076 -- finishing the lesson
            // brings the menu plate (now labelled [CONTINUE_BUTTON]) back
            self.menu_button_visible = true;
            self.menu_button_disabled = false;
        }
        if visit_store && !self.store_button_visible {
            // ref: ZenGarden.cpp 1805-1806 -- the visit-store step shows the
            // shop plate for the first time
            self.store_button_visible = true;
            self.store_button_disabled = false;
        }
        if let Some(player) = self.player.as_mut() {
            if let Some(board) = self.board.as_ref() {
                if board.game_mode == GameMode::GamemodeChallengeZenGarden {
                    board.zen.save_to_player(player);
                }
            }
        }
        for key in advice {
            self.message.set(key, zen_advice_style(key));
        }
        self.drain_board_player_coins();
    }

    /// ref: Board::MouseDown (4363-4495) for the zen board -- route the click
    /// through the garden runtime and apply the shell-only results.
    pub fn zen_click(
        &mut self,
        x: i32,
        y: i32,
        click_count: i32,
        shovel: pvz_core::rect::Rect,
    ) -> pvz_core::zen_runtime::ZenClickOutcome {
        use pvz_core::zen_runtime::ZenClickOutcome;
        let outcome = {
            let Some(board) = self.board.as_mut() else {
                return ZenClickOutcome::Nothing;
            };
            if board.game_mode != GameMode::GamemodeChallengeZenGarden {
                return ZenClickOutcome::Nothing;
            }
            pvz_core::zen_runtime::zen_mouse_down(board, x, y, click_count, shovel)
        };
        if let ZenClickOutcome::SellPrompt(_) = outcome {
            self.open_zen_sell_confirm();
        }
        outcome
    }

    /// ref: ZenGarden::AdvanceCrazyDaveDialog (2069-2100) -- Enter/Space in
    /// zen mode steps Dave's script; 2104 lights the watering can, 2102 hands
    /// out the two starter marigolds.
    pub fn zen_advance_dave(&mut self, strings: &pvz_asset::StringTable) {
        if !self.zen_active() {
            return;
        }
        if self.crazy_dave.message_index == -1 {
            return;
        }
        if self.store.is_some()
            || self
                .board
                .as_ref()
                .is_some_and(|b| b.zen.pending_sale.is_some())
        {
            return;
        }
        let at_2104 = self.crazy_dave.message_index == 2104;
        if at_2104 {
            if let Some(board) = self.board.as_mut() {
                pvz_core::zen_runtime::zen_show_tutorial_arrow_on_watering_can(board);
            }
            let rect = self.board.as_ref().map(|board| {
                let shovel = pvz_core::rect::Rect::new(
                    self.shovel_button.x,
                    self.shovel_button.y,
                    self.shovel_button.width,
                    self.shovel_button.height,
                );
                pvz_core::zen_runtime::zen_button_rect(
                    board,
                    pvz_core::zen_runtime::ZenButton::WateringCan,
                    shovel,
                )
            });
            if let Some(rect) = rect {
                let order = pvz_core::board::Board::make_render_order(
                    pvz_core::enums::RenderLayer::RenderLayerTop,
                    0,
                    0,
                );
                if let Some(id) = self.tutorial_arrow.take() {
                    self.particles.die_by_id(id);
                }
                self.tutorial_arrow = self.spawn_particle(
                    pvz_core::enums::ParticleEffect::ParticleSeedPacketPick,
                    (rect.x + 10) as f32,
                    (rect.y + 10) as f32,
                    order,
                );
            }
        }
        if !self.advance_dave_text_index(strings) {
            self.crazy_dave.leave();
            self.crazy_dave.message_index = -1;
            if let Some(board) = self.board.as_mut() {
                board.zen.dave_message_index = -1;
            }
            return;
        }
        if let Some(board) = self.board.as_mut() {
            board.zen.dave_message_index = self.crazy_dave.message_index;
            pvz_core::zen_runtime::zen_tutorial_gift_if_due(board);
        }
    }

    /// ref: ZenGarden::MouseDownWithMoneySign (455-527) -- the sale confirm.
    pub fn open_zen_sell_confirm(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            CONFIRM_ZEN_SELL_DIALOG_ID,
            "[ZEN_SELL_HEADER]",
            "[ZEN_SELL_LINES]",
            "",
            pvz_ui::dialog::ButtonMode::YesNo,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::ZenSale { accepted: true },
            on_no: DialogIntent::ZenSale { accepted: false },
            store_step: None,
        });
        if let Some(board) = self.board.as_ref() {
            let _ = board;
        }
    }

    /// The image override a wood-sign track should use this frame.
    /// // ref: GameSelector.cpp:932-933
    pub fn wood_sign_override(&self, sign: pvz_ui::selector::WoodSign) -> Option<&'static str> {
        let button = match sign {
            pvz_ui::selector::WoodSign::ChangeUser => pvz_ui::selector::SelectorButton::ChangeUser,
            pvz_ui::selector::WoodSign::Zombatar => pvz_ui::selector::SelectorButton::Zombatar,
        };
        sign.image_override(
            self.selector_hover == Some(button),
            self.selector_down == Some(button),
        )
    }

    /// ref: `CutScene::Update` (1441) + `Board::RemoveCutsceneZombies`
    /// (Board.cpp:5112-5127) -- drop the intro's preview zombies. The C++ marks
    /// them with `mFromWave == -2`; the port uses the same marker.
    pub fn remove_cutscene_zombies(&mut self) {
        let Some(board) = self.board.as_mut() else {
            return;
        };
        let mut doomed = Vec::new();
        for (id, zombie) in board.zombies.iter() {
            if zombie.from_wave == -2 {
                doomed.push(id);
            }
        }
        for id in doomed {
            let _ = board.zombies.free(id);
        }
    }

    /// ref: LawnApp::StartPlaying (366-371) -- the cutscene finished; play begins.
    pub fn start_playing(&mut self) {
        self.scene = Scene::Playing;
        self.scene_age = 0;
        // ref: Board::StartLevel (Board.cpp:1628-1633) -- `mChallenge->StartLevel()`
        // is the second half of the level setup: it hands the bowling level its
        // first wall-nut, its belt timer and the fifteen-tick zombie countdown,
        // and the conveyor modes their first packets.
        let first_time = !self.has_finished_adventure();
        let mut start_advice = Vec::new();
        if let Some(board) = self.board.as_mut() {
            let effects = pvz_core::challenge::challenge_start_level(board);
            let _shell_effects = pvz_core::challenge::apply_board_effects(board, &effects);
            start_advice = std::mem::take(&mut board.pending_tutorial_effects);
            if board.is_scary_potter_level() {
                start_advice.extend(pvz_core::challenge::scary_potter_start(board));
            }
            // ref: CutScene::Update (1447) -> ShowShovel (1326-1342) -- the
            // shovel button appears once the intro is over, for every level
            // past the tutorial's first four. The port never set it, so no
            // level after 1-4 could dig a plant up.
            if pvz_core::cutscene::should_show_shovel(
                board.game_mode,
                board.is_whack_a_zombie_level(),
                board.is_wallnut_bowling_level(),
                board.is_izombie_level(),
                first_time,
                board.level(),
            ) {
                board.base.show_shovel = true;
            }
        }
        self.apply_tutorial_effects(&start_advice);
        // ref: Board.cpp:5676-5688 -- the tutorial texts and the tutorial arrow
        // are the core's call (the same block runs on the original's first
        // playing tick); the shell only applies the resulting advice writes.
        let shovel = self.shovel_button;
        let mut effects = Vec::new();
        if let Some(board) = self.board.as_mut() {
            effects = pvz_core::gameplay::start_playing_tutorial(board, shovel);
        }
        self.apply_tutorial_effects(&effects);
    }

    /// Whether the profile has already beaten the adventure.
    /// // ref: LawnApp::HasFinishedAdventure -- mPlayerInfo->mFinishedAdventure > 0
    pub fn has_finished_adventure(&self) -> bool {
        self.player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false)
    }

    /// ref: mPlayerInfo->mPurchases[STORE_ITEM_PACKET_UPGRADE]
    pub fn packet_upgrades(&self) -> i32 {
        self.player
            .as_ref()
            .map(|p| {
                p.purchases[pvz_core::enums::StoreItem::StoreItemPacketUpgrade as usize] as i32
            })
            .unwrap_or(0)
    }

    /// ref: `LawnApp::HasSeedType` (LawnApp.cpp:2266-2299) plus the store
    /// unlocks -- exactly what the chooser's grid shows.
    fn seed_is_unlocked(&self, seed: pvz_core::enums::SeedType) -> bool {
        use pvz_core::enums::SeedType;
        if self.trial_locked && (seed as i32) >= SeedType::SeedJalapeno as i32 {
            return false;
        }
        // ref: LawnApp::GetSeedsAvailable (LawnApp.cpp:2254-2264) -- the
        // threshold comes from the profile's level, not the current board's.
        // When the almanac is opened from the selector there is no board, so
        // the old `ChooserContext::level()` fallback read level 1 and only the
        // peashooter showed up in the plant grid.
        let seeds_available = match self.player.as_ref() {
            Some(player) => pvz_core::board::Board::seeds_available(
                player.level.max(1),
                player.finished_adventure > 0,
            ),
            // no profile loaded (headless tests / pre-profile boot): keep the
            // board-level fallback the chooser used before
            None => pvz_ui::seed_chooser::ChooserContext::seeds_available(self),
        };
        let purchases = self
            .player
            .as_ref()
            .map(|p| p.purchases)
            .unwrap_or([0; pvz_core::save::player::PURCHASE_COUNT]);
        match seed {
            // SEED_NONE(-1) is "no seed at all"; without this guard the
            // `seed < seeds_available` fallback below called it owned
            SeedType::SeedNone => false,
            SeedType::SeedGatlingpea => purchases[0] > 0,
            SeedType::SeedTwinsunflower => purchases[1] > 0,
            SeedType::SeedGloomshroom => purchases[2] > 0,
            SeedType::SeedCattail => purchases[3] > 0,
            SeedType::SeedWintermelon => purchases[4] > 0,
            SeedType::SeedGoldMagnet => purchases[5] > 0,
            SeedType::SeedSpikerock => purchases[6] > 0,
            SeedType::SeedCobcannon => purchases[7] > 0,
            SeedType::SeedImitater => purchases[8] > 0,
            _ => (seed as i32) < seeds_available,
        }
    }

    /// ref: LawnApp::CheckForGameEnd (1396-1496) -- the board latched
    /// mLevelComplete, so the profile is updated and the next screen picked.
    ///
    /// The C++ runs this once per frame from UpdateFrames and returns
    /// immediately unless mBoard->mLevelComplete; the port calls it from the
    /// tick that set the flag.
    pub fn finish_level(&mut self, events: &mut Vec<SceneEvent>) {
        let level = self
            .board
            .as_ref()
            .map(|b| b.base.level)
            .unwrap_or(self.level);
        // ref: 1401 -- UpdatePlayerProfileForFinishingLevel first
        self.update_profile_for_finishing_level(level);

        // ref: 1403-1435 -- the adventure arm
        if self.game_mode == GameMode::GamemodeAdventure {
            // ref: 1406 -- KillBoard, which erases the mid-level save on a win
            self.delete_saved_game();
            self.board = None;
            self.cutscene = None;
            // ref: AttachmentDie -- the board's attached particle systems go
            // with it, exactly like the C++ attachment holder does on KillBoard
            self.clear_particle_attachments();
            let first_time = !self.has_finished_adventure();
            let award = if first_time && level < 50 {
                // ref: 1408-1411
                Some(pvz_core::enums::AwardType::AwardForlevel)
            } else if level == pvz_core::constants::FINAL_LEVEL {
                // ref: 1412-1422 -- the final level's two notes
                if self
                    .player
                    .as_ref()
                    .map(|p| p.finished_adventure == 1)
                    .unwrap_or(false)
                {
                    Some(pvz_core::enums::AwardType::AwardForlevel)
                } else {
                    Some(pvz_core::enums::AwardType::AwardCreditsZombienote)
                }
            } else if matches!(level, 9 | 19 | 29 | 39 | 49) {
                // ref: 1423-1426
                Some(pvz_core::enums::AwardType::AwardForlevel)
            } else if self.has_unshown_achievements() {
                // ref: 1427-1430
                Some(pvz_core::enums::AwardType::AwardAchievementonly)
            } else {
                None
            };
            match award {
                Some(award) => {
                    events.push(SceneEvent::LeaveBoard);
                    self.show_award_screen(award, events);
                }
                // ref: 1431-1434 -- PreNewGame: the next level starts at once
                None => {
                    events.push(SceneEvent::LeaveBoard);
                    self.level = self.player.as_ref().map(|p| p.level).unwrap_or(1);
                    self.pre_new_game();
                }
            }
            return;
        }

        // ref: 1479-1495 -- every other mode returns to its challenge page;
        // the challenge screen is M6, so the port goes back to the selector.
        events.push(SceneEvent::LeaveBoard);
        self.board = None;
        self.cutscene = None;
        self.clear_particle_attachments();
        self.close_overlay();
    }

    /// ref: LawnApp::UpdatePlayerProfileForFinishingLevel (1294-1394).
    ///
    /// Returns whether a new challenge was unlocked (the C++ uses it to decide
    /// between the award screen and the challenge list).
    pub fn update_profile_for_finishing_level(&mut self, level: i32) -> bool {
        let mut unlocked = false;
        if self.game_mode == GameMode::GamemodeAdventure {
            if let Some(player) = self.player.as_mut() {
                // ref: 1300-1309 -- the final level rolls the adventure over
                if level == pvz_core::constants::FINAL_LEVEL {
                    player.set_level(1);
                    player.finished_adventure = player.finished_adventure.saturating_add(1);
                    if player.finished_adventure == 1 {
                        player.needs_message_on_game_selector = 1;
                    }
                    // ref: 1308 -- ReportAchievement(HomeSecurity)
                    let id = pvz_ui::achievements::achievement_id::HOME_SECURITY;
                    pvz_ui::achievements::give_achievement(&mut player.earned_achievements, id);
                } else {
                    // ref: 1311-1313
                    player.set_level(level + 1);
                }
                // ref: 1315-1318 -- the magic taco reward after 3-4
                if player.finished_adventure == 0 && level == 34 {
                    player.needs_magic_taco_reward = 1;
                }
            }
        } else {
            // ref: 1320-1376 -- the challenge records. The trophy table is not
            // modelled yet, so only the record counter moves.
            let index = self.game_mode as i32
                - pvz_core::enums::GameMode::GamemodeSurvivalNormalStage1 as i32;
            if (0..pvz_core::save::player::CHALLENGE_RECORD_COUNT as i32).contains(&index) {
                if let Some(player) = self.player.as_mut() {
                    player.challenge_records[index as usize] =
                        player.challenge_records[index as usize].wrapping_add(1);
                }
            }
            unlocked = true;
            // ref: 1373-1375 -- the minigame page hands out BeyondTheGrave once
            // all twenty mini-games have a trophy. The trophy count is read
            // after the record above bumped this clear, so it can reach 20 here.
            if pvz_core::challenge_defs::challenge_definition(index as usize)
                .map(|def| def.page == pvz_core::enums::ChallengePage::ChallengePageChallenge)
                .unwrap_or(false)
            {
                let trophies = self
                    .challenge_facts()
                    .num_trophies(pvz_core::enums::ChallengePage::ChallengePageChallenge);
                if trophies == 20 {
                    let id = pvz_ui::achievements::achievement_id::BEYOND_THE_GRAVE;
                    if let Some(player) = self.player.as_mut() {
                        pvz_ui::achievements::give_achievement(&mut player.earned_achievements, id);
                    }
                }
            }
        }
        // ref: 1378-1389 -- the adventure/survival level-end achievements. The
        // board is still alive here (the caller clears it after this call).
        let mut level_end = Vec::new();
        if let Some(board) = self.board.as_ref() {
            let allowed = (board.is_adventure_mode() || board.is_survival_mode())
                && !board.is_scary_potter_level()
                && !board.is_whack_a_zombie_level();
            if allowed {
                let day_with_pool = board.stage.has_pool() && !board.stage.is_night;
                let day_without_pool =
                    !board.stage.has_pool() && !board.stage.has_roof() && !board.stage.is_night;
                if day_with_pool && !board.base.pea_shooter_used {
                    level_end.push(pvz_ui::achievements::achievement_id::DONT_PEA);
                } else if board.stage.has_roof()
                    && !board.has_conveyor_belt_seed_bank()
                    && !board.base.catapult_plants_used
                {
                    level_end.push(pvz_ui::achievements::achievement_id::GROUNDED);
                } else if day_without_pool && board.base.mushroom_and_coffee_beans_only {
                    level_end.push(pvz_ui::achievements::achievement_id::GOOD_MORNING);
                }
                if board.stage.is_night && !board.base.mushrooms_used {
                    level_end.push(pvz_ui::achievements::achievement_id::NO_FUNGUS_AMONG_US);
                }
            }
        }
        if let Some(player) = self.player.as_mut() {
            for id in level_end {
                pvz_ui::achievements::give_achievement(&mut player.earned_achievements, id);
            }
        }
        // ref: 1391 -- WriteCurrentUserConfig
        self.persist_player();
        unlocked
    }

    /// ref: HasUnshownAchievements (LawnApp.cpp:83) -- an earned achievement
    /// the award screen has not reeled yet.
    pub fn has_unshown_achievements(&self) -> bool {
        self.player
            .as_ref()
            .map(|p| {
                pvz_ui::achievements::has_unshown(&p.earned_achievements, &p.shown_achievements)
            })
            .unwrap_or(false)
    }

    /// ref: LawnApp::ShowAwardScreen (469-477) -- the level note.
    pub fn show_award_screen(
        &mut self,
        award: pvz_core::enums::AwardType,
        events: &mut Vec<SceneEvent>,
    ) {
        let level = self.player.as_ref().map(|p| p.level).unwrap_or(1);
        let finished = self.has_finished_adventure();
        // ref: 58-69 -- the reel marks every earned achievement as shown, so it
        // only plays once
        let mut reel = Vec::new();
        if let Some(player) = self.player.as_mut() {
            reel = pvz_ui::achievements::build_reel(
                &player.earned_achievements,
                &mut player.shown_achievements,
            );
        }
        // ref: 235-242 -- a reel takes the note over until its continue lands
        self.award =
            Some(pvz_ui::award::AwardScreen::new(award, level, finished).with_achievements(reel));
        self.last_level_award = Some(award);
        self.scene = Scene::Award;
        self.scene_age = 0;
        self.board_result = pvz_core::enums::BoardResult::BoardresultWon;
        // ref: AwardScreen.cpp:245-252 -- the award screen's constructor:
        // a paper note stops all music and plays FOLEY_PAPER; every other
        // award keeps the zen garden theme playing (MakeSureMusicIsPlaying).
        if pvz_ui::award::is_paper_note(award, level) {
            events.push(SceneEvent::MusicChange("STOP_MUSIC"));
            events.push(SceneEvent::Sound("FOLEY_PAPER"));
        } else {
            events.push(SceneEvent::EnsureTune(MusicTune::ZenGarden));
        }
        events.push(SceneEvent::ShowAward);
    }

    /// ref: AwardScreen::StartButtonPressed (474-573) -- the note's start
    /// button and the story interludes the adventure runs between areas: the
    /// almanac at level 15, the store at 25 / 35 / 42, the zen garden at 45.
    pub fn leave_award_screen(&mut self, events: &mut Vec<SceneEvent>) {
        self.award = None;
        self.mouse_down = false;
        let level = self.player.as_ref().map(|p| p.level).unwrap_or(1);
        // ref: 504-518 -- a rolled-over adventure replays from level 1
        if level == 1 && self.has_finished_adventure() {
            self.level = 1;
            self.close_overlay();
            return;
        }
        // ref: 521-566 -- the story interludes before the next level
        match level {
            // ref: 523-526 -- level 15 opens the almanac first
            15 => {
                self.award_interlude = true;
                self.open_almanac_dialog(pvz_core::enums::SeedType::SeedNone, -1);
                return;
            }
            // ref: 529-546 -- level 25 sells the full version
            25 => {
                self.open_award_store(301);
                return;
            }
            // ref: 549-553
            35 => {
                self.open_award_store(601);
                return;
            }
            // ref: 555-559 -- the roof's mid-area store
            42 => {
                self.open_award_store(3100);
                return;
            }
            // ref: 561-566 -- the finished adventure hands over to the zen
            // garden; the selector gate uses the same mode
            45 => {
                self.game_mode = GameMode::GamemodeChallengeZenGarden;
                self.level = level;
                self.pre_new_game();
                self.setup_for_zen_tutorial(events);
                return;
            }
            _ => {}
        }
        // ref: 569-570 -- KillAwardScreen + PreNewGame(GAMEMODE_ADVENTURE)
        self.game_mode = GameMode::GamemodeAdventure;
        self.level = level;
        self.pre_new_game();
        let _ = events;
    }

    /// Open the store's intro dialog over the award screen.
    ///
    /// // ref: `ShowStoreScreen` + `SetupForIntro` + `WaitForResult`
    /// (AwardScreen.cpp:529-559) -- the adventure resumes once the store
    /// closes, so `award_interlude` tells `close_overlay` to build the next
    /// level instead of returning to the selector.
    fn open_award_store(&mut self, intro: i32) {
        self.award_interlude = true;
        self.store_parent = Some(Scene::Award);
        self.store = Some(pvz_ui::store::StoreScreen::new(
            self,
            pvz_ui::store::StoreIntro::Dialog(intro),
        ));
        self.scene = Scene::Overlay(OverlayKind::Store);
        self.scene_age = 0;
    }

    /// ref: LawnApp::EndLevel (565-581) -- the level restarts from scratch.
    ///
    /// Reached from the game-over box's TRY_AGAIN plate and from
    /// `CutScene::ZombieWonClick` (a click once the lost cut scene is over).
    pub fn try_again(&mut self) {
        self.board = None;
        self.cutscene = None;
        self.zombies_won_reanim = None;
        self.final_wave_reanim = None;
        self.game_mode = GameMode::GamemodeAdventure;
        self.level = self.player.as_ref().map(|p| p.level).unwrap_or(1);
        self.pre_new_game();
    }

    /// ref: Board::ZombiesWon (5049-5115) + GameOverDialog -- the plain
    /// game-over box the lost cut scene ends on.
    pub fn open_game_over_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            GAME_OVER_DIALOG_ID,
            "[GAME_OVER]",
            "",
            "[TRY_AGAIN]",
            pvz_ui::dialog::ButtonMode::Footer,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            // ref: Dialog::ID_FOOTER (LawnDialog.cpp:512-516) -- EndLevel
            on_yes: DialogIntent::TryAgain,
            // ref: the main-menu plate (LawnDialog.cpp:491-511)
            on_no: DialogIntent::GameOverToMenu,
            store_step: None,
        });
    }
}

/// ref: `AnimateBoard` (1202-1224) -- where each sod-roll reanimation lands.
///
/// Level 1 rolls one strip at (0, 0); levels 2 and 4 roll two, offset by the
/// number of rows the strip covers.
fn sod_roll_placements(level: i32) -> Vec<(f32, f32)> {
    match level {
        1 => vec![(0.0, 0.0)],
        2 => vec![(-102.0, 0.0), (111.0, 0.0)],
        4 => vec![(-198.0, -3.0), (203.0, -3.0)],
        _ => Vec::new(),
    }
}

/// ref: `CutScene::PlaceStreetZombies` (501-601) -- fill the street behind the
/// house with one preview zombie per wave entry, scaled to the preview
/// capacity.
///
/// The zombies are ordinary board zombies placed at `from_wave = -2`, which is
/// the C++'s marker for "this one is a cutscene prop": the wave logic skips
/// them (`RemoveCutsceneZombies` sweeps them when the intro ends) but the
/// draw path paints them like any other zombie.
fn place_intro_zombies(board: &mut Board, already_placed: bool, events: &mut Vec<SceneEvent>) {
    if already_placed {
        return;
    }
    // ref: 507-508 -- the boss level has no preview
    if board.is_final_boss_level() {
        return;
    }
    let facts = pvz_core::cutscene::StreetZombieFacts {
        is_final_boss: board.is_final_boss_level(),
        is_stormy_night: board.is_stormy_night_level(),
        is_little_trouble: board.is_little_trouble_level(),
        is_mini_boss: board.is_mini_boss_level(),
        adventure_mode: board.is_adventure_mode(),
        bobsled_bonanza: board.game_mode
            == pvz_core::enums::GameMode::GamemodeChallengeBobsledBonanza,
        last_stand: board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeLastStand,
        stage_has_pool: board.stage.has_pool(),
    };
    let street = pvz_core::cutscene::StreetFacts {
        stage_has_pool: board.stage.has_pool(),
        stage_has_roof: board.stage.has_roof(),
        stage_has_fog: board.stage_has_fog(),
        is_little_trouble: board.is_little_trouble_level(),
        can_show_almanac_or_store: true,
        war_and_peas_2: board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeWarAndPeas2,
        is_bungee_blitz: board.is_bungee_blitz_level(),
    };
    let waves = board.zombies_in_wave_roster();
    let allowed = board.zombie_allowed_types();
    // ref: the preview placement draws from the board's own generator, so a
    // replay of the same level lines the same zombies up
    let placed = pvz_core::cutscene::place_street_zombies(
        &waves,
        &allowed,
        &facts,
        &street,
        &mut board.rand,
    );
    for preview in placed {
        // ref: 139 -- AddZombieInRow(type, gridY, -2)
        if let Some(index) =
            pvz_core::gameplay::add_zombie_in_row(board, preview.spawn_type, preview.row, -2)
        {
            if let Some(zombie) = board.zombies.get_at_mut(index as u32) {
                zombie.pos_x = preview.pos_x;
                zombie.pos_y = preview.pos_y;
                zombie.render_order = preview.render_order;
            }
        }
    }
    let _ = events;
}

/// ref: CutScene::ClearUpsellBoard (CutScene.cpp:1742-1778) -- wipe the board
/// the opening film is about to take over: every entity array and the mowers
/// are freed, the ice timers reset, and the shell drops its live particle
/// systems and cut-scene reanimations (the C++ kills every system and every
/// reanimation except Dave's two).
fn clear_upsell_board(session: &mut AppSession) {
    if let Some(board) = session.board.as_mut() {
        for row in 0..pvz_core::board::MAX_GRID_SIZE_Y {
            board.base.ice_timer[row] = 0;
            board.base.ice_min_x[row] = pvz_core::constants::BOARD_WIDTH;
        }
        board.zombies.free_all();
        board.plants.free_all();
        board.coins.free_all();
        board.projectiles.free_all();
        board.grid_items.free_all();
        board.lawn_mowers.free_all();
        // ref: 1775 -- mPoolSparklyParticleID = PARTICLESYSTEMID_NULL
        board.base.pool_sparkly_particle_id = 0;
        // the logical half of the same reset (the shell owns the live reanims)
        board.pending_sounds.clear();
        board.pending_level_end_events.clear();
        board.pending_tutorial_effects.clear();
        board.pending_particles.clear();
        board.pending_particle_detaches.clear();
        board.pending_player_coins = 0;
        board.pending_almanac_defeats.clear();
        board.charred_reanims.clear();
        board.splash_reanims.clear();
        board.effect_reanims.clear();
    }
    let live: Vec<u32> = session.particles.systems().iter().map(|s| s.id).collect();
    for id in live {
        session.particles.die_by_id(id);
    }
    session.cutscene_reanims.clear();
}

/// ref: CutScene::LoadIntroBoard (CutScene.cpp:1790-1846) -- the garden the
/// opening cinematic pans across.
///
/// The C++ plants a full seven-column garden and lines sixteen zombies up on
/// it, then pre-updates the board 100 times with `mPreUpdatingBoard` set so
/// everything is already settled when the first frame is drawn. The port
/// plants the plants and zombies here and leaves the pre-update to the caller
/// (the `LoadBoard` cue in `tick_intro`), which also runs `clear_upsell_board`
/// first, like the C++.
pub fn load_intro_board(board: &mut Board) {
    use pvz_core::enums::{SeedType, ZombieType};
    // ref: 1795-1822 -- the plants, in C++ order
    let plants: [(i32, i32, SeedType); 28] = [
        (0, 1, SeedType::SeedThreepeater),
        (0, 2, SeedType::SeedLilypad),
        (0, 2, SeedType::SeedPeashooter),
        (0, 3, SeedType::SeedLilypad),
        (0, 3, SeedType::SeedPeashooter),
        (0, 4, SeedType::SeedSunflower),
        (1, 0, SeedType::SeedThreepeater),
        (1, 1, SeedType::SeedSunflower),
        (1, 2, SeedType::SeedLilypad),
        (1, 2, SeedType::SeedSunflower),
        (1, 4, SeedType::SeedThreepeater),
        (1, 5, SeedType::SeedThreepeater),
        (2, 0, SeedType::SeedSunflower),
        (2, 1, SeedType::SeedPeashooter),
        (2, 3, SeedType::SeedLilypad),
        (2, 3, SeedType::SeedPeashooter),
        (2, 4, SeedType::SeedSunflower),
        (2, 5, SeedType::SeedSunflower),
        (3, 0, SeedType::SeedTorchwood),
        (3, 4, SeedType::SeedThreepeater),
        (4, 2, SeedType::SeedLilypad),
        (4, 2, SeedType::SeedTorchwood),
        (5, 1, SeedType::SeedTorchwood),
        (5, 4, SeedType::SeedTorchwood),
        (5, 5, SeedType::SeedTorchwood),
        (6, 0, SeedType::SeedSpikeweed),
        (6, 4, SeedType::SeedSpikeweed),
        (7, 1, SeedType::SeedSpikeweed),
    ];
    for (grid_x, grid_y, seed) in plants {
        let _ = pvz_core::gameplay::add_plant(board, grid_x, grid_y, seed, SeedType::SeedNone);
    }
    // ref: 1823-1838 -- the horde, in C++ order
    let zombies: [(ZombieType, f32, i32); 16] = [
        (ZombieType::ZombieNormal, 460.0, 0),
        (ZombieType::ZombieFootball, 680.0, 0),
        (ZombieType::ZombieTrafficCone, 730.0, 0),
        (ZombieType::ZombieNormal, 810.0, 0),
        (ZombieType::ZombieTrafficCone, 670.0, 1),
        (ZombieType::ZombieNormal, 740.0, 1),
        (ZombieType::ZombieNormal, 880.0, 1),
        (ZombieType::ZombieNormal, 500.0, 2),
        (ZombieType::ZombieTrafficCone, 680.0, 2),
        (ZombieType::ZombiePail, 604.0, 3),
        (ZombieType::ZombieSnorkel, 880.0, 3),
        (ZombieType::ZombieNormal, 600.0, 4),
        (ZombieType::ZombiePail, 690.0, 4),
        (ZombieType::ZombieNormal, 780.0, 4),
        (ZombieType::ZombieCatapult, 730.0, 5),
        (ZombieType::ZombieNormal, 590.0, 5),
    ];
    for (zombie_type, pixel_x, grid_y) in zombies {
        let _ = add_upsell_zombie(board, zombie_type, pixel_x, grid_y);
    }
}

/// ref: `CutScene::AddUpsellZombie` (CutScene.cpp:1780-1788) -- a zombie at an
/// exact pixel position, standing on the row's baseline.
fn add_upsell_zombie(
    board: &mut Board,
    zombie_type: pvz_core::enums::ZombieType,
    pixel_x: f32,
    grid_y: i32,
) -> Option<usize> {
    let index = pvz_core::gameplay::add_zombie_in_row(board, zombie_type, grid_y, 0)?;
    // ref: 1784-1787 -- `GetPosYBasedOnRow(theGridY)` is the row baseline, then
    // `SetRow` and `mX/mY = (int)mPosX/mPosY`
    let pos_y = board.pos_y_based_on_row(pixel_x, grid_y);
    let zombie = board.zombies.get_at_mut(index as u32)?;
    zombie.pos_x = pixel_x;
    zombie.pos_y = pos_y;
    zombie.row = grid_y;
    Some(index)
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

/// Add the title bar's sprout (or zombie head) the moment its trigger crossed.
///
/// // ref: TitleScreen.cpp:453-492 -- `AddReanimation(REANIM_LOADBAR_SPROUT)`
/// at the absolute `aTriggerPoint[i] + 225`, y=511, `mAnimRate = 18`,
/// `REANIM_PLAY_ONCE_AND_HOLD`; the mirrored pair (1/3) flips, the middle one
/// (2) rides 5 px higher and stretches 1.1x1.3, the zombie head (4) pulls 20 px
/// left and adds the groan sample. Every one plays the flower pop.
fn spawn_title_sprout(session: &mut AppSession, index: usize, events: &mut Vec<SceneEvent>) {
    // the C++ position is absolute (trigger + 225), so the bar's own x plays
    // no part in it
    let layout: SproutLayout = sprout_layout(index);
    let path = if layout.zombiehead {
        pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimLoadbarZombiehead,
        )
    } else {
        pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimLoadbarSprout,
        )
    };
    let Some(path) = path else {
        return;
    };
    session.title_reanims.push(CutsceneReanim {
        path,
        x: layout.x,
        y: layout.y,
        age: 0,
        scale_x: if layout.flip_x { -1.0 } else { 1.0 },
        scale_y: if layout.stretch { 1.3 } else { 1.0 },
        anim_time: 0.0,
        anim_rate: 18.0,
        loop_once_and_hold: true,
        play_once: false,
        layer: None,
        track_color: None,
        shake_track: None,
        shake_override: 0.0,
    });
    // the stretch also widens 1.1x; the scale fields carry one factor per axis
    if layout.stretch {
        if let Some(entry) = session.title_reanims.last_mut() {
            entry.scale_x = 1.1;
        }
    }
    events.push(SceneEvent::Sound("SOUND_LOADINGBAR_FLOWER"));
    if layout.zombie_sound {
        // ref: 484-486 -- the zombie head groans along with the flower pop
        events.push(SceneEvent::Sound("SOUND_LOADINGBAR_ZOMBIE"));
    }
}

/// Advance every screen-space reanimation one logic tick.
///
/// // ref: LawnApp::UpdateReanimations (LawnApp.cpp:2630-2665) -- the C++ walks
/// `mEffectSystem->mReanimationHolder->mReanimations` and calls `Update()` on
/// each. The port has two such lists (the cut scene's sod roll / banner and the
/// title bar's sprouts); both advance here so the shell and the offline
/// snapshot tool drive them identically.
///
/// Each entry keeps its own playback phase: the asset store holds one
/// `Reanimation` per pak path, and the five loading-bar sprouts share
/// `reanim/LoadBar_sprout.reanim` while being born many ticks apart. Writing
/// the entry's phase into the shared instance, updating, and reading it back is
/// what keeps them independent.
pub fn advance_screen_reanims(session: &mut AppSession, assets: &mut crate::assets::AssetStore) {
    // ref: Board::Update (5712-5718) -- a paused board returns before the
    // effect system ticks, so the cut scene's own screen reanimations (the
    // sod roll, the Ready-Set-Plant banner, the zombies-won brain, the final
    // wave banner) freeze with it. The title bar's sprouts are not owned by
    // the board and keep going.
    let board_paused = session
        .board
        .as_ref()
        .is_some_and(|board| board.base.paused);
    if !board_paused {
        for entry in session
            .cutscene_reanims
            .iter_mut()
            .chain(session.zombies_won_reanim.iter_mut())
            .chain(session.final_wave_reanim.iter_mut())
        {
            advance_screen_reanim_entry(entry, assets);
        }
    }
    for entry in session.title_reanims.iter_mut() {
        advance_screen_reanim_entry(entry, assets);
    }
    // ref: the reanimation holder prunes dead instances -- the FINAL WAVE
    // banner plays once (REANIM_PLAY_ONCE) and is gone afterwards
    if session.final_wave_reanim.is_some() {
        let dead = session
            .final_wave_reanim
            .as_ref()
            .and_then(|entry| assets.reanim_whole(entry.path))
            .map(|reanim| reanim.dead)
            .unwrap_or(false);
        if dead {
            session.final_wave_reanim = None;
        }
    }
}

/// Advance one screen-space reanimation entry and carry its phase back.
fn advance_screen_reanim_entry(
    entry: &mut CutsceneReanim,
    assets: &mut crate::assets::AssetStore,
) {
    // Load on demand: the C++ loads the definition inside AddReanimation
    // (ReanimationInitialize, Reanimator.cpp:397-421), which is what makes
    // the very first Update advance the phase. `reanim_get_mut` only sees
    // already-loaded instances, so a sprout born this tick would sit frozen
    // on frame 0 -- and frame 0 of `LoadBar_sprout.reanim` has every track
    // marked invisible (`<f>-1</f>`), so nothing would draw at all.
    if let Some(reanim) = assets.reanim_whole(entry.path) {
        configure_screen_reanim(reanim, entry, true);
        reanim.anim_time = entry.anim_time;
        if entry.age == 0 {
            // the shared per-path instance may still be dead from the
            // previous level's one-shot (AddReanimation always starts a
            // fresh Reanimation in the C++)
            reanim.dead = false;
            reanim.anim_time = entry.anim_time;
            reanim.loop_count = 0;
            reanim.last_frame_time = -1.0;
        }
        reanim.update();
        entry.anim_time = reanim.anim_time;
    }
    entry.age = entry.age.saturating_add(1);
}

/// Advance the whack-a-zombie hammer cursor reanimation one logic tick.
///
/// // ref: CursorObject::Update (CursorObject.cpp:49-72) -- the cursor object
/// owns `mReanimCursorID` (REANIM_HAMMER) and advances it here, on the same
/// tick as the entities. `Board::Update` skips `UpdateGameObjects` while
/// paused (5712-5718), so the hammer stops mid-swing too.
pub fn advance_cursor_reanim(session: &mut AppSession, assets: &mut crate::assets::AssetStore) {
    if session.scene != Scene::Playing {
        return;
    }
    let Some(board) = session.board.as_mut() else {
        return;
    };
    if board.base.paused || board.cursor_tool != Some(pvz_core::board::CursorTool::Hammer) {
        return;
    }
    let Some(path) =
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimHammer)
    else {
        return;
    };
    let Some(reanim) = assets.reanim_whole(path) else {
        return;
    };
    // ref: Challenge::StartLevel (195-199) -- PlayReanim(anim_whack_zombie,
    // PLAY_ONCE_AND_HOLD, 0, 24.0); the swing resets the time to 0.2.
    if reanim.current_layer() != Some("anim_whack_zombie") {
        reanim.play_reanim(
            "anim_whack_zombie",
            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
            0,
            24.0,
        );
    }
    reanim.loop_type = pvz_reanim::ReanimLoopType::PlayOnceAndHold;
    reanim.anim_rate = 24.0;
    reanim.anim_time = board.cursor_hammer_anim_time;
    reanim.update();
    board.cursor_hammer_anim_time = reanim.anim_time;
}

/// Advance the vase-breaker's hammer reanimation one tick and open the pot
/// once the swing has completed its first loop.
///
/// // ref: Challenge::ScaryPotterMalletPot (3802-3813) + Challenge::Update ->
/// ScaryPotterUpdate (1919-1922, 3780-3800).
pub fn advance_challenge_mallet(
    session: &mut AppSession,
    assets: &mut crate::assets::AssetStore,
) {
    // ref: Challenge::Update (Challenge.cpp:1893-1901) -- a paused board
    // returns before ScaryPotterUpdate, so the pot hammer stops mid-swing
    // and the pot only opens after the resume.
    if session
        .board
        .as_ref()
        .is_some_and(|board| board.base.paused)
    {
        return;
    }
    let Some(entry) = session.challenge_mallet.as_mut() else {
        return;
    };
    let loop_count = {
        let Some(reanim) = assets.reanim_whole(entry.path) else {
            return;
        };
        if entry.age == 0 {
            reanim.dead = false;
            reanim.last_frame_time = -1.0;
            reanim.play_reanim(
                "anim_pot_open",
                pvz_reanim::ReanimLoopType::PlayOnceAndHold,
                0,
                40.0,
            );
        }
        reanim.loop_type = pvz_reanim::ReanimLoopType::PlayOnceAndHold;
        reanim.anim_rate = 40.0;
        reanim.anim_time = entry.anim_time;
        reanim.update();
        entry.anim_time = reanim.anim_time;
        reanim.loop_count
    };
    entry.age = entry.age.saturating_add(1);
    if loop_count <= 0 {
        return;
    }
    let effects = {
        session.challenge_mallet = None;
        if let Some(board) = session.board.as_mut() {
            pvz_core::challenge::scary_potter_update(board, loop_count)
        } else {
            Vec::new()
        }
    };
    session.apply_tutorial_effects(&effects);
}

/// Apply an entry's layer / colour / shake / rate / loop settings to the shared
/// `Reanimation` instance before it is advanced or drawn.
///
/// // ref: Reanimation::Update (Reanimator.cpp:507-511) -- the shake roll;
/// SetFramesForLayer (1061-1069); SetShakeOverride (1113-1116).
///
/// `roll_shake` is true only on the update tick: the C++ rolls new shake
/// offsets in `Update`, so the draw path must reuse the values the update
/// wrote instead of rolling them again.
pub fn configure_screen_reanim(
    reanim: &mut pvz_reanim::Reanimation,
    entry: &CutsceneReanim,
    roll_shake: bool,
) {
    if let Some(layer) = entry.layer {
        if reanim.current_layer() != Some(layer) {
            // ref: SetFramesForLayer -- resets the playback phase
            reanim.set_frames_for_layer(layer);
        }
    }
    // ref: TitleScreen.cpp:465 -- `mAnimRate = 18.0`; 0 keeps the
    // definition's own rate (the sod roll and the banner do)
    if entry.anim_rate > 0.0 {
        reanim.anim_rate = entry.anim_rate;
    }
    // ref: 466 -- `REANIM_PLAY_ONCE_AND_HOLD`
    if entry.loop_once_and_hold {
        reanim.loop_type = pvz_reanim::ReanimLoopType::PlayOnceAndHold;
    }
    // ref: Reanimation::Reanimation (Reanimator.cpp:309-333) -- a bare
    // AddReanimation starts REANIM_PLAY_ONCE; the FINAL WAVE banner relies on
    // playing once and dying
    if entry.play_once {
        reanim.loop_type = pvz_reanim::ReanimLoopType::PlayOnce;
    }
    if let Some((track, color)) = entry.track_color {
        if let Some(idx) = reanim.find_track_index(track) {
            if let Some(inst) = reanim.track_instances.get_mut(idx) {
                inst.track_color = color;
            }
        }
    }
    if roll_shake && entry.shake_override > 0.0 {
        if let Some(track) = entry.shake_track {
            if let Some(idx) = reanim.find_track_index(track) {
                if let Some(inst) = reanim.track_instances.get_mut(idx) {
                    // ref: Reanimation::Update (507-511) -- RandRangeFloat over
                    // -override..override; the port hashes age+track instead of
                    // drawing from the shared RNG so replays stay deterministic.
                    inst.shake_x = screen_shake(entry.age, idx, 0) * entry.shake_override;
                    inst.shake_y = screen_shake(entry.age, idx, 1) * entry.shake_override;
                }
            }
        }
    }
}

/// Deterministic stand-in for `RandRangeFloat(-1.0, 1.0)` of the shake roll.
fn screen_shake(age: i32, track: usize, axis: usize) -> f32 {
    let mut x = (age as u32)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((track as u32).wrapping_mul(0x85EB_CA6B))
        .wrapping_add((axis as u32).wrapping_mul(0xC2B2_AE35));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    // 0..=u32::MAX -> -1..1
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Route a quick-load key the way the C++ ladder does.
///
/// // ref: TitleScreen.cpp:391-438 -- Z fast-loads the zen garden, M is the
/// plain LoadingCompleted, S/C/P add ShowChallengeScreen, U/I are PreNewGame
/// calls, R shows the credits (the port has no credits screen yet -- recorded
/// as a gap), and T fast-loads adventure. Every route that is not FastLoad
/// goes through LoadingCompleted first.
fn apply_title_quick_load(
    session: &mut AppSession,
    destination: QuickLoadDestination,
    events: &mut Vec<SceneEvent>,
) {
    match destination {
        QuickLoadDestination::Menu => {
            apply_exit(session, SceneExit::TitleDone, events);
        }
        QuickLoadDestination::Survival => {
            apply_exit(session, SceneExit::TitleDone, events);
            session.open_challenge(ChallengePage::ChallengePageSurvival);
        }
        QuickLoadDestination::Challenge => {
            apply_exit(session, SceneExit::TitleDone, events);
            session.open_challenge(ChallengePage::ChallengePageChallenge);
        }
        QuickLoadDestination::Puzzle => {
            apply_exit(session, SceneExit::TitleDone, events);
            session.open_challenge(ChallengePage::ChallengePagePuzzle);
        }
        QuickLoadDestination::Credits => {
            // ref: 429-434 -- ShowCreditScreen; the port has no credits scene,
            // so the LoadingCompleted half still runs (the selector shows).
            tracing::debug!("quick-load credits: no credits screen in the port yet");
            apply_exit(session, SceneExit::TitleDone, events);
        }
        QuickLoadDestination::ZenGarden => {
            // ref: 391-393 -- FastLoad(GAMEMODE_CHALLENGE_ZEN_GARDEN)
            session.game_mode = GameMode::GamemodeChallengeZenGarden;
            session.pre_new_game();
        }
        QuickLoadDestination::Adventure => {
            // ref: 435-438 -- FastLoad(GAMEMODE_ADVENTURE) behind the cheat keys
            session.game_mode = GameMode::GamemodeAdventure;
            session.pre_new_game();
        }
        QuickLoadDestination::Upsell => {
            // ref: 411-416 -- PreNewGame(GAMEMODE_UPSELL, false)
            session.game_mode = GameMode::GamemodeUpsell;
            session.pre_new_game();
        }
        QuickLoadDestination::Intro => {
            // ref: 417-422 -- PreNewGame(GAMEMODE_INTRO, false)
            session.game_mode = GameMode::GamemodeIntro;
            session.pre_new_game();
        }
    }
}

/// One tick of the scene machine. `loading_progress` feeds the title bar
/// (the asset thread's progress, 0..1; 1 = done). Events the shell applies
/// come back in the list.
pub fn tick(session: &mut AppSession, loading_progress: f32, events: &mut Vec<SceneEvent>) {
    session.scene_age += 1;
    // set inside the match: the chooser builds after the cutscene borrow ends
    let mut pending_chooser = false;
    // set inside the SeedChoosing arm: that scene's driver runs after it
    let mut pending_chooser_tick = false;
    // the gameplay events of this tick (sounds and counters the shell applies)
    let mut gameplay_events: Vec<pvz_core::gameplay::GameEvent> = Vec::new();
    match session.scene {
        Scene::Title => {
            // ref: TitleScreen::Update -- the logo sequence + loading bar. The
            // loading-thread completion is noticed *inside* the screen's own
            // update (TitleScreen.cpp:386-443), so the shell no longer calls
            // finish_loading here.
            session.title.mark_drawn();
            // ref: TitleScreen::KeyDown (548-551) -- the quick-load keys need
            // `mCheatKeys && mPlayerInfo`; the shell owns both facts.
            session.title.cheat_keys_enabled = session.cheat_keys && session.player.is_some();
            for action in session.title.update(loading_progress) {
                match action {
                    TitleAction::Sprout { index } => {
                        spawn_title_sprout(session, index, events);
                    }
                    TitleAction::QuickLoad(destination) => {
                        apply_title_quick_load(session, destination, events);
                    }
                    TitleAction::None | TitleAction::Start => {}
                }
            }
            // ref: TitleScreen.cpp:228 -- the first-draw transition starts the
            // title music (MusicTitleScreenInit: load mainmusic, play the title
            // theme). The shell's music router degrades to a no-op when the pak
            // carries no decodable MAINMUSIC track (MO3 needs libopenmpt).
            if !session.title_music_started {
                session.title_music_started = true;
                events.push(SceneEvent::Tune(MusicTune::TitleCrazyDaveMainTheme));
            }
        }
        Scene::Selector => {
            // ref: GameSelector.cpp:283 -- the selector constructor calls
            // MakeSureMusicIsPlaying(TITLE_CRAZY_DAVE_MAIN_THEME) so the title
            // theme keeps playing over the menu (and again after the store /
            // almanac overlays return, 1237/1243). The event is idempotent on
            // the audio side, so sending it each tick is cheap and covers every
            // way back into the selector.
            //
            // But once a mode door was pressed ClickedAdventure has already
            // called StopAllMusic (GameSelector.cpp:1145) and the 450-tick
            // countdown runs without music; re-arming the title theme here
            // would restart it right after the click.
            if !session.starting_game {
                events.push(SceneEvent::EnsureTune(MusicTune::TitleCrazyDaveMainTheme));
            }
            // ref: GameSelector.cpp:758-766 -- a mode door was pressed and the
            // selector runs its starting-game countdown before building the
            // board: the zombie hand rises, the adventure button flickers, and
            // after 450 ticks the selector is killed and the level starts.
            if session.starting_game {
                session.starting_game_counter += 1;
                // ref: 794 -- the adventure button flickers between grey and
                // white while the countdown runs (the render layer reads the
                // counter to pick the tint).
                // ref: 795 -- an evil laugh plays part-way through.
                if session.starting_game_counter == 125 {
                    events.push(SceneEvent::Sound("SOUND_EVILLAUGH"));
                }
                if session.starting_game_counter > 450 {
                    // ref: 762-793 -- KillGameSelector, then route the level.
                    session.starting_game = false;
                    session.starting_game_counter = 0;
                    route_starting_game(session, events);
                }
            }
            // ref: GameSelector.cpp:836-843 -- with no profile the selector
            // parks in SELECTOR_NEW_USER and puts the create box up. The port
            // keeps asking every tick, so a cancel on a first run reopens it
            // instead of leaving a selector with no player.
            session.ensure_new_user_dialog();
            // ref: GameSelector.cpp:853-865 -- once the doors have landed, a
            // completed adventure raises its one-shot note
            if session.player.is_some() && session.scene_age > SELECTOR_SIGN_SETTLE_TICKS {
                session.take_selector_message();
            }
        }
        Scene::LevelIntro | Scene::SeedChoosing => {
            // ref: CutScene::Update (1422-1427) -- GAMEMODE_INTRO hands the
            // whole tick to UpdateIntro and returns: no dave, no staging, no
            // chooser. The film pans the board over its own pool lawn and
            // starts the real adventure at TimeIntro_End.
            if session.game_mode == GameMode::GamemodeIntro {
                tick_intro(session, events);
                return;
            }
            // ref: CutScene::Update -- the shell already owns the flags
            let Some(cutscene) = session.cutscene.as_mut() else {
                return;
            };
            let Some(board) = session.board.as_ref() else {
                return;
            };
            // ref: CutScene.cpp:1103-1128 -- Dave walks in at
            // TimeEarlyDaveEnterStart, starts his numbered pitch at
            // TimeEarlyDaveEnterEnd, and a non-scrolling cut scene jumps its
            // clock to the pan-left end once he has left. The port used to walk
            // him in at TimeIntroEnd and never started the pitch at all, so the
            // 1-5 opening had no Dave voice box.
            let non_scrolling = pvz_core::cutscene::is_non_scrolling_cutscene(board);
            let cue = cutscene.dave_cue(non_scrolling);
            if cue == pvz_core::cutscene::DaveCue::Enter {
                let stormy = board.is_stormy_night_level();
                let mut rand = |min: i32, max: i32| {
                    let span = (max - min).max(1);
                    min + (session.scene_age * 37) % span
                };
                session.crazy_dave.enter(stormy, &mut rand);
            }
            if let pvz_core::cutscene::DaveCue::Talk(index) = cue {
                events.push(SceneEvent::DaveTalk(index));
            }
            // the cut scene's time-stop check reads the mirror, not the app's
            // own field
            cutscene.crazy_dave_message_index = session.crazy_dave.message_index;
            let loop_count = session.dave_loop_count;
            let mut rand = |min: i32, max: i32| {
                let span = (max - min).max(1);
                min + (session.scene_age * 37) % span
            };
            session.crazy_dave.update(loop_count, &mut rand);
            // ref: Board::Update (5733) -- mAdvice->Update() runs from the
            // board's own update, so the level-intro advice (the house name)
            // keeps counting down behind the pan. The port only ticked the
            // line while playing, which froze the intro's message on screen.
            session.message.update();
            let finished = session
                .player
                .as_ref()
                .map(|p| p.finished_adventure > 0)
                .unwrap_or(false);
            // ref: CutScene::Update (1410) -- IsInShovelTutorial stops the
            // clock, which is what holds the 1-5 opening until the player has
            // dug the tutorial peashooters up
            let in_shovel =
                pvz_core::cutscene::Cutscene::is_in_shovel_tutorial(board.base.tutorial_state);
            let upsell = false;
            cutscene.update(board, finished, in_shovel, upsell, &mut Vec::new());
            // ref: CutScene::AnimateBoard (1096-1324) -- the intro's staging.
            //
            // This is what makes the adventure opening *move*: the board pans
            // right off the house, the seed bank slides down and darkens, the
            // sod rolls over the tutorial lawn, the mowers roll on and the
            // Ready-Set-Plant banner drops in. Without it the player saw a
            // still picture of the day lawn for the whole cutscene.
            let choose_seeds = board.choose_seeds_on_current_level(finished);
            let screen_width = pvz_core::constants::BOARD_WIDTH;
            // ref: StartLevelIntro (685) -- the bank starts one bank height up
            // (IMAGE_SEEDBANK->GetHeight(); the art is 87 px tall)
            let seed_bank_height = pvz_core::seed_bank::SEED_BANK_HEIGHT;
            let no_bank = board.is_challenge_without_seed_bank();
            let current_board_x = board.offset_x;
            let staging = cutscene.animate_board(
                choose_seeds,
                seed_bank_height,
                screen_width,
                no_bank,
                current_board_x,
            );
            // ref: CutScene::PlaceStreetZombies (501-601) -- the zombies that
            // line up on the street behind the house while the intro pans
            // right. This is the biggest visible piece of the original opening
            // and the port never placed them at all.
            let place_zombies = cutscene.preloaded && !session.cutscene_placed_zombies;
            // ref: CutScene::AnimateBoard (1249-1265) -- the mowers roll onto
            // the lawn during the intro. Without this they stay parked at
            // -160, where a zombie walking to BOARD_EDGE (-100) is never
            // overlapped by the mower and the level is simply lost.
            let roll_in = cutscene.lawn_mower_roll_in();
            // ref: AnimateBoard 1202-1224 -- the sod roll spawns one REANIM_SODROLL
            // per covered row (levels 1/2/4 differ in where it lands)
            if staging.sod_roll_started {
                let level = board.base.level;
                for (y, offset_x) in sod_roll_placements(level) {
                    session.cutscene_reanims.push(CutsceneReanim {
                        path: "reanim/SodRoll.reanim",
                        x: offset_x,
                        y,
                        age: 0,
                        scale_x: 1.0,
                        scale_y: 1.0,
                        anim_time: 0.0,
                        anim_rate: 0.0,
                        loop_once_and_hold: false,
                        play_once: false,
                        layer: None,
                        track_color: None,
                        shake_track: None,
                        shake_override: 0.0,
                    });
                }
                events.push(SceneEvent::SodRollStarted);
            }
            if staging.sod_roll_ended {
                events.push(SceneEvent::SodRollEnded);
            }
            // ref: 1306-1314 -- the Ready-Set-Plant banner at (400, 324)
            if staging.ready_set_plant {
                session.cutscene_reanims.push(CutsceneReanim {
                    path: "reanim/StartReadySetPlant.reanim",
                    x: 400.0,
                    y: 324.0,
                    age: 0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    anim_time: 0.0,
                    anim_rate: 0.0,
                    loop_once_and_hold: false,
                    play_once: false,
                    layer: None,
                    track_color: None,
                    shake_track: None,
                    shake_override: 0.0,
                });
                events.push(SceneEvent::ReadySetPlant);
                // ref: CutScene.cpp:1310-1313 -- the banner levels fade the
                // music out over 150 ticks unless this is the final boss.
                if !board.is_final_boss_level() {
                    events.push(SceneEvent::MusicFadeOut(150));
                }
            }
            // ref: CutScene.cpp:1315-1321 -- the banner-less levels fade the
            // music out early (200 ticks), again except the final boss.
            if staging.music_fade_early && !board.is_final_boss_level() {
                events.push(SceneEvent::MusicFadeOut(200));
            }
            // ref: CutScene::PlaceLawnItems (603-621, 1244-1247) -- the free
            // flower pots a roof level starts with; a survival repick replays
            // the intro with the previous stage's board still standing.
            // ref: CutScene::Update (1399-1406) calls PlaceLawnItems as soon
            // as the board is preloaded on a non-scrolling level or one
            // without a seed chooser; the final boss (StartLevelIntro 884-888)
            // does it too. Together with the pan-left start (1244-1247) these
            // are the four C++ call sites.
            let place_lawn_items = cutscene.preloaded
                && !session.cutscene_placed_lawn_items
                && (staging.place_lawn_items
                    || board.is_final_boss_level()
                    || pvz_core::cutscene::is_non_scrolling_cutscene(board)
                    || !board.choose_seeds_on_current_level(finished));
            let survival_repick = pvz_core::cutscene::is_survival_repick(
                board.is_survival_mode(),
                board.challenge.survival_stage,
                true,
            );
            if place_lawn_items {
                session.cutscene_placed_lawn_items = true;
                events.push(SceneEvent::PlaceLawnItems);
            }
            if place_lawn_items && !survival_repick {
                // ref: CutScene::PlaceLawnItems (603-621) -- the free pots, then
                // the store-bought rake (PlaceRake 1536-1570)
                let rake_slot = pvz_core::enums::StoreItem::StoreItemRake as usize;
                let mut rake_purchase = session
                    .player
                    .as_ref()
                    .map(|p| p.purchases[rake_slot])
                    .unwrap_or(0);
                if let Some(board) = session.board.as_mut() {
                    pvz_core::cutscene::add_flower_pots(board);
                    pvz_core::cutscene::place_rake(board, &mut rake_purchase);
                }
                if let Some(player) = session.player.as_mut() {
                    player.purchases[rake_slot] = rake_purchase;
                }
            }
            if let Some(board) = session.board.as_mut() {
                board.offset_x = staging.board_x;
                board.offset_y = 0;
                board.seed_bank.x = staging.seed_bank_x;
                board.seed_bank.y = staging.seed_bank_y;
                board.seed_bank.cut_scene_darken = staging.seed_bank_darken;
                board.base.sod_position = staging.sod_position;
                // ref: CutScene::AnimateBoard (1267-1279) -- the fog's blow-back
                // countdown is clamped to 200 and ticks down once the fog
                // roll-in point of the intro is reached.
                if staging.fog_roll_in {
                    board.roll_in_fog_for_intro();
                }
                // ref: CutScene::AnimateBoard (1281-1286) -- the storm flash
                // fires at the pan-right end minus 1 s and at the pan-left end.
                if staging.storm_flash && board.is_stormy_night_level() {
                    board.challenge.challenge_state =
                        pvz_core::enums::ChallengeState::StatechallengeStormFlash2;
                    board.challenge.challenge_state_counter = 310;
                }
                // ref: CutScene.cpp:1233-1241 -- the night level's gravestones
                // start growing out of the ground here and puff their dirt.
                if staging.gravestones_started {
                    board.base.enable_gravestones = true;
                    board.add_all_grave_stone_particles();
                }
                for (row, pos_x) in roll_in {
                    for index in 0..board.lawn_mowers.max_used_count() {
                        if let Some(mower) = board.lawn_mowers.get_at_mut(index) {
                            if mower.row == row {
                                mower.visible = true;
                                mower.pos_x = pos_x;
                            }
                        }
                    }
                }
                // ref: PlaceStreetZombies (501-601) -- the preview zombies
                if place_zombies {
                    place_intro_zombies(board, session.cutscene_placed_zombies, events);
                }
            }
            if place_zombies {
                session.cutscene_placed_zombies = true;
            }

            if cutscene.seed_choosing {
                if session.scene != Scene::SeedChoosing {
                    pending_chooser = true;
                    session.scene = Scene::SeedChoosing;
                }
            } else if session.scene == Scene::SeedChoosing {
                session.scene = Scene::LevelIntro;
            }
            pending_chooser_tick = session.scene == Scene::SeedChoosing;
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
                if let Some(board) = session.board.as_ref() {
                    match start_game_music_tune(board) {
                        Some(tune) => events.push(SceneEvent::Tune(tune)),
                        None => events.push(SceneEvent::MusicChange("STOP_MUSIC")),
                    }
                }
            }
            // ref: Board::Update (5693-5805) -- the entity arrays tick under the
            // intro as well: the preview zombies on the street animate but do
            // not walk (Zombie.cpp:4354), the tutorial plants breathe, a
            // projectile already in flight lands. UpdateGame's wave clock stays
            // frozen outside SCENE_PLAYING (5651-5654); Board::update now
            // gates main_counter itself, so no save/restore is needed here.
            // ref: LawnApp::PlayFoley (1952-1965) / PlaySample (3203-3209) --
            // the cut scene's mute flag drops the board's queued sounds
            let muted = board_sounds_muted(session.cutscene.as_ref());
            // ref: CutScene::IsBeforePreloading (954-957) -- the intro is
            // still inside SCENE_LEVEL_INTRO (also while the seed chooser is
            // up) and has not preloaded yet.
            let before_preloading = session
                .cutscene
                .as_ref()
                .is_some_and(|cutscene| cutscene.is_before_preloading());
            if let Some(board) = session.board.as_mut() {
                board.update(false);
                // ref: Challenge::Update (1888-1906) -- the storm flash state
                // machine and the rain splashes tick during the intro too: the
                // board widget updates in SCENE_LEVEL_INTRO.
                pvz_core::challenge::update_weather(
                    board,
                    pvz_core::enums::GameScenes::SceneLevelIntro,
                    before_preloading,
                );
                if muted {
                    board.pending_sounds.clear();
                } else {
                    for sound in board.pending_sounds.drain(..) {
                        events.push(SceneEvent::Sound(sound));
                    }
                }
            }
            session.drain_board_player_coins();
            session.drain_board_almanac_defeats();
        }
        Scene::Playing => {
            // ref: Board::Update (5712-5718) -- a paused board only ticks the
            // challenge, and the continue box that TryLoadGame raises owns the
            // screen until the player answers it. The C++ gets the same freeze
            // from mGameScene staying out of SCENE_PLAYING while the box is up.
            if session.continue_dialog.is_some() {
                return;
            }
            // The zen garden is its own board loop (C++ Board::Update 5703-5706
            // ticks mZenGarden, and the sun / wave / seed-bank half never runs
            // in this mode): hand the whole tick to the garden.
            if session.zen_active() {
                session.tick_zen(events);
                return;
            }
            let mut pending_clear_advice = false;
            let mut pending_dave_talk: Option<i32> = None;
            // ref: Board::Update 5709 -- mApp->UpdateCrazyDave() every tick
            let loop_count = session.dave_loop_count;
            let mut rand = |min: i32, max: i32| {
                // the port keeps the blink interval deterministic per tick so a
                // replay of the same input yields the same sequence
                let span = (max - min).max(1);
                min + (session.scene_age * 37) % span
            };
            session.crazy_dave.update(loop_count, &mut rand);
            // ref: MessageWidget::Update (238-256) -- the advice line counts
            // down its remaining time each playing tick.
            session.message.update();

            // ref: Board::Update (Board.cpp:5693-5800) -- the board drives its
            // six entity arrays every tick. This is what makes the zombies
            // walk, the plants fire and the coins fall.
            let shovel = session.shovel_button;
            let dave_on_screen =
                session.crazy_dave.state != pvz_core::enums::CrazyDaveState::CrazyDaveOff;
            let mut tutorial_effects = Vec::new();
            // ref: LawnApp::PlayFoley (1952-1958) -- the board's queued sounds
            // are dropped while the cut scene's mute flag is up
            let muted = board_sounds_muted(session.cutscene.as_ref());
            if let Some(board) = session.board.as_mut() {
                board.update(true);
                // advice written by a pot opened inside a zombie's explosion
                tutorial_effects.extend(std::mem::take(&mut board.pending_tutorial_effects));

                // ref: Board::Update (5734) -- UpdateTutorial runs before the
                // level clock below, so a hint that fires on the wave/packet
                // countdown sees the values the previous tick left behind.
                tutorial_effects.extend(pvz_core::gameplay::update_tutorial(board, shovel));

                // ref: mApp->PlayFoley / PlaySample -- the entity logic (the
                // cherry bomb's blast, ...) queues its one-shots on the board;
                // the shell turns them into scene sound events here.
                if muted {
                    board.pending_sounds.clear();
                } else {
                    for sound in board.pending_sounds.drain(..) {
                        events.push(SceneEvent::Sound(sound));
                    }
                }

                // ref: Coin.cpp:1224 -- a collected award coin queued the
                // end-of-level fanfare on the board; play it here.
                if !board.pending_level_end_events.is_empty() {
                    for event in board.pending_level_end_events.drain(..) {
                        match event {
                            // ref: Board.cpp:1828 -- FadeOutLevel stops the level
                            // tune before the one-shot win jingle.
                            pvz_core::level_end::LevelEndEvent::StopAllMusic => {
                                events.push(SceneEvent::MusicChange("STOP_MUSIC"))
                            }
                            pvz_core::level_end::LevelEndEvent::WinMusic => {
                                events.push(SceneEvent::MusicChange("WIN_MUSIC"))
                            }
                            pvz_core::level_end::LevelEndEvent::FinalFanfare => {
                                events.push(SceneEvent::Sound("FOLEY_FINAL_FANFARE"))
                            }
                            pvz_core::level_end::LevelEndEvent::LightFill => {
                                events.push(SceneEvent::Sound("SOUND_LIGHTFILL"))
                            }
                            pvz_core::level_end::LevelEndEvent::MowerScore => {
                                events.push(SceneEvent::Sound("SOUND_POINTS"))
                            }
                            pvz_core::level_end::LevelEndEvent::LevelComplete => {}
                            pvz_core::level_end::LevelEndEvent::ClearAdvice => {
                                pending_clear_advice = true;
                            }
                            pvz_core::level_end::LevelEndEvent::ScaryPotterDaveTalk(index) => {
                                pending_dave_talk = Some(index);
                            }
                        }
                    }
                }

                // ref: UpdateGame (5651-5691) -- the sun and the waves. The
                // board's own `update` above already did the single
                // `mMainCounter++` of UpdateGame (Board.cpp:5654); the port
                // used to add a second increment here, which ran every
                // main_counter-keyed animation (the fog wobble among them) at
                // double speed.
                pvz_core::gameplay::update_sun_spawning(board, true);
                tutorial_effects.extend(pvz_core::gameplay::update_zombie_spawning(
                    board,
                    &mut gameplay_events,
                ));
                tutorial_effects.extend(pvz_core::gameplay::update_seed_packets(board));
                // ref: Challenge::Update (1888-1906) -- the storm flash
                // countdown and the rain splashes run before the conveyor;
                // SCENE_PLAYING is never "before preloading".
                pvz_core::challenge::update_weather(
                    board,
                    pvz_core::enums::GameScenes::ScenePlaying,
                    false,
                );
                // ref: Challenge::Update (1888-1914) -- a conveyor level runs
                // its belt every playing tick. This is the only place a belt
                // packet is ever created, so without it the ten bowling slots
                // stayed empty for the whole level.
                if board.has_conveyor_belt_seed_bank() {
                    pvz_core::challenge::update_conveyor_belt(board);
                }
                // ref: Challenge::Update (1923-1938) -- the hidden seed bank
                // of a scary-potter / whack-a-zombie level slides in, and the
                // whack-a-zombie lesson ladder advances.
                pvz_core::challenge::update_challenge_seed_bank(board);
                if board.is_whack_a_zombie_level() {
                    pvz_core::challenge::whack_a_zombie_update(board);
                }

                // ref: the zombies' eat check runs after their move, exactly
                // like Zombie::Update calls UpdateZombieEating at the end
                let zombie_count = board.zombies.max_used_count();
                for index in 0..zombie_count {
                    let alive = board
                        .zombies
                        .get_at(index)
                        .map(|z| !z.dead)
                        .unwrap_or(false);
                    if !alive {
                        continue;
                    }
                    if let Some(slot) = board.zombies.get_at_mut(index) {
                        slot.zombie_age = slot.zombie_age.wrapping_add(1);
                    }
                    pvz_core::gameplay::zombie_eating(board, index as usize, &mut gameplay_events);
                }

                // ref: UpdateProgressMeter (5690)
                pvz_core::gameplay::update_progress_meter(board);
            }
            session.apply_tutorial_effects(&tutorial_effects);
            session.drain_board_player_coins();
            session.drain_board_almanac_defeats();

            // ref: the `mApp->PlaySample`/`PlayFoley` calls the gameplay code makes
            // (Board.cpp:5227/5231/5245, Zombie.cpp:7111, Board.cpp:2055) -- the
            // core reports the semantic events, the shell turns them into the
            // sample ids the audio backend plays.
            for gameplay_event in gameplay_events.drain(..) {
                match gameplay_event {
                    // ref: Board.cpp:5220 -- AddReanimation(0, 30,
                    // RENDER_LAYER_ABOVE_UI, REANIM_FINAL_WAVE): the banner
                    // plays its whole definition once on the default loop type
                    // (REANIM_PLAY_ONCE) and dies.
                    pvz_core::gameplay::GameEvent::FinalWaveBanner => {
                        if session.final_wave_reanim.is_none() {
                            if let Some(path) = pvz_core::reanim_defs::reanim_file(
                                pvz_core::reanim_defs::ReanimationType::ReanimFinalWave,
                            ) {
                                session.final_wave_reanim = Some(CutsceneReanim {
                                    path,
                                    x: 0.0,
                                    y: 30.0,
                                    age: 0,
                                    scale_x: 1.0,
                                    scale_y: 1.0,
                                    anim_time: 0.0,
                                    anim_rate: 0.0,
                                    loop_once_and_hold: false,
                                    play_once: true,
                                    layer: None,
                                    track_color: None,
                                    shake_track: None,
                                    shake_override: 0.0,
                                });
                            }
                        }
                    }
                    other => {
                        if let Some(sound) = game_event_sound(other) {
                            events.push(SceneEvent::Sound(sound));
                        }
                    }
                }
            }

            // ref: Board::AddSunMoney (Board.cpp:8433-8439) -- crossing 8000 sun
            // in a single level earns Sunny Days. give_achievement leaves it
            // unshown, so the level-end reel plays it once.
            if let Some(board) = session.board.as_ref() {
                if board.base.sun_money >= 8000 {
                    if let Some(player) = session.player.as_mut() {
                        pvz_ui::achievements::give_achievement(
                            &mut player.earned_achievements,
                            pvz_ui::achievements::achievement_id::SUNNY_DAYS,
                        );
                    }
                }
            }

            // ref: Board::Update (5783-5788) -- the entity and timer step, then
            // the level-end sequence that latches mLevelComplete
            let finished = session.has_finished_adventure();
            let packet_upgrades = session.packet_upgrades();
            let mut level_complete = false;
            if let Some(board) = session.board.as_mut() {
                // ref: 4646-4649 -- CheckForBoardEdge runs inside every live
                // zombie's UpdatePlaying; the port runs it after the array walk
                // so a zombie that reaches the house loses the level
                let zombie_count = board.zombies.max_used_count();
                let mut reached_house = None;
                for index in 0..zombie_count {
                    let alive = board
                        .zombies
                        .get_at(index)
                        .map(|z| !z.dead)
                        .unwrap_or(false);
                    if !alive {
                        continue;
                    }
                    if pvz_core::level_end::check_for_board_edge(board, index as usize) {
                        reached_house = Some(index as usize);
                        break;
                    }
                }
                if let Some(index) = reached_house {
                    // ref: Board::ZombiesWon (5049-5115) -- the plain game over
                    session.board_result = pvz_core::enums::BoardResult::BoardresultLost;
                    pvz_core::level_end::walk_into_house(board, index);
                    session.scene = Scene::ZombiesWon;
                    session.zombies_won_reanim = None;
                    // ref: 5054/5103 ClearAdvice + 5106 TutorialArrowRemove --
                    // the advice line and its arrow must not survive the cut over
                    session.message.clear();
                    if let Some(id) = session.tutorial_arrow.take() {
                        session.particles.die_by_id(id);
                    }
                    // ref: 5104 -> CutScene::StartZombiesWon (1455-1463) -- the
                    // clock resets, the menu button / shovel hide, all music
                    // stops and the lose sample plays
                    for effect in
                        pvz_core::cutscene::start_zombies_won(&mut session.zombies_won_time)
                    {
                        match effect {
                            pvz_core::cutscene::StartZombiesWonEffect::HideMenuButton => {
                                session.menu_button_visible = false;
                            }
                            pvz_core::cutscene::StartZombiesWonEffect::HideShovel => {
                                board.base.show_shovel = false;
                            }
                            pvz_core::cutscene::StartZombiesWonEffect::StopAllMusic => {
                                events.push(SceneEvent::MusicChange("STOP_MUSIC"));
                            }
                            // ref: Board::StopAllZombieSounds (4999-5007) --
                            // the port's zombie loops are not wired to foley yet,
                            // so there is nothing to stop here
                            pvz_core::cutscene::StartZombiesWonEffect::StopAllZombieSounds => {}
                            pvz_core::cutscene::StartZombiesWonEffect::PlayLoseMusic => {
                                events.push(SceneEvent::Sound("SOUND_LOSEMUSIC"));
                            }
                        }
                    }
                } else {
                    // ref: UpdateLevelEndSequence (1677-1772)
                    for event in
                        pvz_core::level_end::update_level_end_sequence(board, finished, dave_on_screen)
                    {
                        match event {
                            pvz_core::level_end::LevelEndEvent::LevelComplete => {
                                level_complete = true
                            }
                            pvz_core::level_end::LevelEndEvent::LightFill => {
                                events.push(SceneEvent::Sound("SOUND_LIGHTFILL"))
                            }
                            pvz_core::level_end::LevelEndEvent::MowerScore => {
                                events.push(SceneEvent::Sound("SOUND_POINTS"))
                            }
                            pvz_core::level_end::LevelEndEvent::StopAllMusic => {
                                events.push(SceneEvent::MusicChange("STOP_MUSIC"))
                            }
                            pvz_core::level_end::LevelEndEvent::WinMusic => {
                                events.push(SceneEvent::MusicChange("WIN_MUSIC"))
                            }
                            pvz_core::level_end::LevelEndEvent::FinalFanfare => {
                                events.push(SceneEvent::Sound("FOLEY_FINAL_FANFARE"))
                            }
                            pvz_core::level_end::LevelEndEvent::ClearAdvice => {
                                pending_clear_advice = true;
                            }
                            pvz_core::level_end::LevelEndEvent::ScaryPotterDaveTalk(index) => {
                                pending_dave_talk = Some(index);
                            }
                        }
                    }
                    if muted {
                        board.pending_sounds.clear();
                    } else {
                        for sound in board.pending_sounds.drain(..) {
                            events.push(SceneEvent::Sound(sound));
                        }
                    }
                }
                let _ = packet_upgrades;
            }
            if pending_clear_advice {
                session.message.clear();
            }
            if let Some(index) = pending_dave_talk {
                session.crazy_dave_enter();
                events.push(SceneEvent::DaveTalk(index));
            }

            // ref: LawnApp::CheckForGameEnd (1396-1496) -- the board latched
            // mLevelComplete, so the level really is over
            if level_complete {
                session.finish_level(events);
            }
        }
        Scene::ZombiesWon => {
            // ref: CutScene::Update (1385-1390) + UpdateZombiesWon (1465-1522)
            // -- the clock advances ten ticks a frame and every marker fires
            let survival = session
                .board
                .as_ref()
                .map(|b| b.is_survival_mode())
                .unwrap_or(false);
            let mut won_events = Vec::new();
            pvz_core::cutscene::update_zombies_won(
                &mut session.zombies_won_time,
                survival,
                0,
                &mut won_events,
            );
            for event in won_events {
                use pvz_core::cutscene::ZombiesWonEvent;
                match event {
                    // ref: 1467-1470 -- pan right over the house
                    ZombiesWonEvent::PanBoard(offset) => {
                        if let Some(board) = session.board.as_mut() {
                            board.offset_x = offset;
                        }
                    }
                    // ref: 1472-1475 -- two chomps before the brain graphic
                    ZombiesWonEvent::FoleyChomp => events.push(SceneEvent::Sound("FOLEY_CHOMP")),
                    // ref: 1478-1489 -- the brain-eating reanimation at
                    // (-BOARD_OFFSET, 0), anim rate 12, played once and held
                    ZombiesWonEvent::SpawnBrainGraphic => {
                        if session.zombies_won_reanim.is_none() {
                            let path = pvz_core::reanim_defs::reanim_file(
                                pvz_core::reanim_defs::ReanimationType::ReanimZombiesWon,
                            )
                            .unwrap_or("reanim/ZombiesWon.reanim");
                            session.zombies_won_reanim = Some(CutsceneReanim {
                                path,
                                x: -(pvz_core::constants::BOARD_OFFSET as f32),
                                y: 0.0,
                                age: 0,
                                scale_x: 1.0,
                                scale_y: 1.0,
                                anim_time: 0.0,
                                anim_rate: 12.0,
                                loop_once_and_hold: true,
                                play_once: false,
                                layer: Some("ZombiesWon"),
                                track_color: Some(("fullscreen", [0.0, 0.0, 0.0, 1.0])),
                                shake_track: Some("ZombiesWon"),
                                shake_override: 0.0,
                            });
                        }
                        events.push(SceneEvent::Sound("FOLEY_SCREAM"));
                    }
                    // ref: 1491-1498 -- the brain graphic shakes between 7000 and 8000
                    ZombiesWonEvent::ShakeOn => {
                        if let Some(entry) = session.zombies_won_reanim.as_mut() {
                            entry.shake_override = 1.0;
                        }
                    }
                    ZombiesWonEvent::ShakeOff => {
                        if let Some(entry) = session.zombies_won_reanim.as_mut() {
                            entry.shake_override = 0.0;
                        }
                    }
                    // ref: 1499-1502 -- swap to the "anim_screen" layer; the
                    // layer switch resets the playback phase (SetFramesForLayer)
                    ZombiesWonEvent::SwitchToScreenFrames => {
                        if let Some(entry) = session.zombies_won_reanim.as_mut() {
                            entry.layer = Some("anim_screen");
                            entry.anim_time = 0.0;
                        }
                    }
                    // ref: 1504-1521 -- the box comes up at LOST_TIME_END
                    ZombiesWonEvent::GameOver(_flags) => session.open_game_over_dialog(),
                }
            }
            // ref: Board::Update -> Challenge::Update (1888-1906) -- the lost
            // screen still runs the board: the storm freezes into FLASH_3 and
            // the rain keeps falling.
            let muted = board_sounds_muted(session.cutscene.as_ref());
            if let Some(board) = session.board.as_mut() {
                pvz_core::challenge::update_weather(
                    board,
                    pvz_core::enums::GameScenes::SceneZombiesWon,
                    false,
                );
                if muted {
                    board.pending_sounds.clear();
                } else {
                    for sound in board.pending_sounds.drain(..) {
                        events.push(SceneEvent::Sound(sound));
                    }
                }
            }
        }
        Scene::Award => {
            // ref: AwardScreen::Update (425-450)
            let pointer = session.pointer;
            let down = session.mouse_down;
            let dialog_open = session.dialog.is_some();
            if let Some(screen) = session.award.as_mut() {
                screen.update(pointer, down, dialog_open);
            }
        }
        Scene::Overlay(kind) => {
            // ref: `AchievementsWidget::Update` (82-106) -- the scroll decays by
            // one per tick, so the panel only moves while something drives it
            if kind == OverlayKind::Achievements {
                if let Some(list) = session.achievements.as_mut() {
                    list.update(600);
                }
            }
            // ref: `AwardScreen::Update` (425-450) -- the buttons track the
            // pointer and the note's fade counts down once per tick
            if kind == OverlayKind::Help {
                let pointer = session.pointer;
                let down = session.mouse_down;
                let dialog_open = session.dialog.is_some();
                if let Some(screen) = session.award.as_mut() {
                    screen.update(pointer, down, dialog_open);
                }
            }
        }
    }
    if pending_chooser && session.chooser.is_none() {
        // ref: CutScene::Update -- the chooser builds the first time
        // mSeedChoosing goes up
        session.chooser = Some(SeedChooserScreen::new(session));
        // ref: CutScene::StartSeedChooser (1354) -- `mMouseVisible = true`, so
        // the hand cursor and the seed tooltips appear over the grid
        if let Some(chooser) = session.chooser.as_mut() {
            chooser.mouse_visible = true;
        }
    }
    if pending_chooser_tick && session.chooser.is_some() {
        session.tick_chooser();
    }
    // ref: Board::Update (5772-5781) -- the board's pool clock and its
    // persistent pool-sparkly particle. Runs after the scene tick so it sees
    // the board this tick produced; non-board scenes are a no-op.
    session.update_pool_effect();
}

impl AppSession {
    /// The options box's layout for whoever opened it.
    ///
    /// The draw path and the click routing both go through this so the plates
    /// that are painted are exactly the plates that answer.
    /// // ref: `NewOptionsDialog::NewOptionsDialog` (80-111) -- the three stone
    /// plates and the slider offsets depend on the opener, not only on the
    /// screen underneath.
    pub fn options_layout(&self) -> pvz_ui::options_draw::OptionsLayout {
        // the selector's door opens the tall variant (DoNewOptions(true))
        let mut layout = pvz_ui::options_draw::OptionsLayout::new(self.board.is_none());
        layout.zen_garden = matches!(
            self.game_mode,
            GameMode::GamemodeChallengeZenGarden | GameMode::GamemodeTreeOfWisdom
        );
        // ref: 100-111 -- during the level intro Restart and View Almanac are
        // hidden. The seed chooser's menu plate runs inside that same scene, so
        // the flag comes from the opener rather than from the scene the overlay
        // itself is in.
        layout.level_intro = self.scene == Scene::LevelIntro || self.options_from_chooser;
        layout.can_show_almanac = true;
        layout
    }

    /// One frame of `SeedChooserScreen::Update` (513-553).
    ///
    /// The chooser used to be built and never ticked: the seed packets the
    /// player picks never left the chooser grid, so the bank stayed empty and
    /// Lets Rock could never be pressed. The C++ ticks the chooser from the
    /// widget manager on every frame while it is up; the port drives it here.
    pub fn tick_chooser(&mut self) {
        let dialog_count = self.dialog.is_some() as i32;
        let (chooser, rest) = self.split_chooser();
        let mut shell = ChooserShell { open_scene: None };
        let action = chooser.update(rest as &mut dyn ChooserContext, &mut shell, dialog_count);
        match action {
            // ref: 437-438 -- the lawn is fully in view; tell the player how to
            // come back
            pvz_ui::seed_chooser::ViewLawnAction::ShowAdvice => {
                self.message.set(
                    "[CLICK_TO_CONTINUE]",
                    pvz_core::enums::MessageStyle::MessageStyleHintStay,
                );
            }
            // ref: 454 -- the chooser is back on screen
            pvz_ui::seed_chooser::ViewLawnAction::ClearAdvice => {
                self.message.clear();
            }
            pvz_ui::seed_chooser::ViewLawnAction::None => {}
        }
    }

    /// One press inside the Imitater box. Returns `true` when a mimic was
    /// chosen (the box closed and the chooser took it).
    /// // ref: ImitaterDialog::MouseDown (164-186)
    pub fn imitater_press(&mut self, x: i32, y: i32) -> bool {
        let Some(mut dialog) = self.imitater_dialog.take() else {
            return false;
        };
        let answer = {
            let facts = imitater_facts_for(self);
            dialog.mouse_down(&facts, x, y)
        };
        match answer {
            pvz_ui::imitater_dialog::ImitaterAnswer::Picked(seed) => {
                // ref: 172-179 -- install the mimic, then KillDialog
                let (chooser, rest) = self.split_chooser();
                let mut shell = ChooserShell { open_scene: None };
                chooser.imitater_dialog_picked(rest as &mut dyn ChooserContext, &mut shell, seed);
                // the press that opened the box is long gone; without this the
                // Imitater plate stays painted in its held frame
                chooser.mouse_held = false;
                self.scene = Scene::SeedChoosing;
                self.scene_age = 0;
                true
            }
            _ => {
                self.imitater_dialog = Some(dialog);
                false
            }
        }
    }

    /// ESC inside the Imitater box.
    /// // ref: Dialog::KeyDown -- `ID_NO` then `KillDialog`
    pub fn imitater_key(&mut self, key: u32) -> bool {
        let Some(dialog) = self.imitater_dialog.as_ref() else {
            return false;
        };
        if dialog.key_down(key) == pvz_ui::imitater_dialog::ImitaterAnswer::Closed {
            self.close_overlay();
            return true;
        }
        false
    }
}

/// Re-size the Imitater box with the real font metrics.
/// // ref: ImitaterDialog.cpp:38 -- CalcSize runs in the ctor, when the fonts
/// are already loaded in the C++
pub fn settle_imitater_dialog(session: &mut AppSession, store: &crate::assets::AssetStore) {
    let Some(dialog) = session.imitater_dialog.as_mut() else {
        return;
    };
    let translate = |key: &str| store.strings().translate(key);
    dialog.settle(&crate::render::CanvasFontMetrics::new(store), &translate);
}

/// The facts the Imitater box asks the chooser.
/// // ref: 70/103/126-127 -- HasSeedType / SeedNotAllowedToPick /
/// SeedNotRecommendedToPick
fn imitater_facts_for(session: &AppSession) -> pvz_ui::imitater_dialog::ImitaterFacts<'_> {
    pvz_ui::imitater_dialog::ImitaterFacts {
        has_seed: Box::new(|seed| ChooserContext::has_seed_type(session, seed)),
        not_allowed: Box::new(|seed| {
            session
                .chooser
                .as_ref()
                .map(|chooser| chooser.seed_not_allowed_to_pick(session, seed))
                .unwrap_or(false)
        }),
        not_recommended: Box::new(|seed| {
            session
                .chooser
                .as_ref()
                .map(|chooser| chooser.seed_not_recommended_to_pick(session, seed))
                .unwrap_or(0)
        }),
    }
}

/// The hover tooltip inside the Imitater box. // ref: ShowToolTip (110-156)
pub fn tick_imitater_tooltip(session: &mut AppSession, store: &crate::assets::AssetStore) {
    use pvz_core::enums::SeedType;
    let Some(mut dialog) = session.imitater_dialog.take() else {
        return;
    };
    let translate = |key: &str| store.strings().translate(key);
    // ref: 146 -- "Imitater <Plant>" for the title
    let name_of = |seed: SeedType, imitater: SeedType| {
        let translated = |s: SeedType| translate(&pvz_ui::award::plant_name_key(s));
        if seed == SeedType::SeedImitater && imitater != SeedType::SeedNone {
            format!("{} {}", translated(seed), translated(imitater))
        } else {
            translated(seed)
        }
    };
    let tooltip_of = |seed: SeedType| translate(&pvz_ui::award::plant_tooltip_key(seed));
    {
        let facts = imitater_facts_for(session);
        let (x, y) = (dialog.last_mouse_x, dialog.last_mouse_y);
        dialog.show_tool_tip(&facts, x, y, store, &name_of, &tooltip_of, &translate);
    }
    session.imitater_dialog = Some(dialog);
}

/// Whether the Imitater box wants the hand cursor at this point.
pub fn imitater_wants_hand(session: &AppSession, x: i32, y: i32) -> bool {
    let Some(dialog) = session.imitater_dialog.as_ref() else {
        return false;
    };
    let facts = imitater_facts_for(session);
    dialog.wants_hand_cursor(&facts, x, y)
}

/// Move the Imitater box's pointer. // ref: the widget manager's last mouse
pub fn imitater_mouse_move(session: &mut AppSession, x: i32, y: i32) {
    if let Some(dialog) = session.imitater_dialog.as_mut() {
        dialog.last_mouse_x = x;
        dialog.last_mouse_y = y;
    }
}

/// The chooser's hover tooltip. // ref: SeedChooserScreen::ShowToolTip (853-938)
///
/// The C++ runs this from SeedChooserScreen::Update (542); the port needs the
/// decoded fonts and the string table to size and fill the box, so the shell
/// calls it from its logic tick (and from a snapshot) instead.
pub fn tick_chooser_tooltip(session: &mut AppSession, store: &crate::assets::AssetStore) {
    use pvz_core::enums::SeedType;
    let translate = |key: &str| store.strings().translate(key);
    // ref: Plant::GetNameString (Plant.cpp:5037-5052) -- an Imitater shows its
    // own name followed by the mimic's
    let name_of = |seed: SeedType, imitater: SeedType| {
        let translated = |s: SeedType| translate(&pvz_ui::award::plant_name_key(s));
        if seed == SeedType::SeedImitater && imitater != SeedType::SeedNone {
            format!("{} {}", translated(seed), translated(imitater))
        } else {
            translated(seed)
        }
    };
    // ref: Plant::GetToolTip (5054-5059)
    let tooltip_of = |seed: SeedType| translate(&pvz_ui::award::plant_tooltip_key(seed));
    let dialog_count = session.dialog.is_some() as i32;
    let (chooser, rest) = session.split_chooser();
    chooser.show_tool_tip(
        rest as &mut dyn ChooserContext,
        true,
        true,
        dialog_count,
        store,
        &name_of,
        &tooltip_of,
        &translate,
    );
}

/// The tooltip that follows the pointer over the in-level seed bank.
/// // ref: `Board::UpdateToolTip` (Board.cpp:3295-3561)
///
/// The original keeps `mToolTip` on the board and fills it from its own update;
/// the port fills it here because every string has to be translated and the
/// box has to be measured with the decoded fonts. It draws no title -- the
/// label is the plant's name and the warning is what blocks using the card.
pub fn tick_board_tooltip(session: &mut AppSession, store: &crate::assets::AssetStore) {
    let metrics: &dyn pvz_ui::tooltip::FontMetrics = store;
    // ref: ToolTipWidget::Update -- the warning line's flash counter
    session.board_tooltip.update();
    // ref: 3197 + CanInteractWithBoardButtons (4561-4578) -- a box, a paused
    // board or a tool in hand all hide the tooltip
    let dialog_open = session.dialog.is_some()
        || session.continue_dialog.is_some()
        || session.user_dialog.is_some()
        || session.new_user_dialog.is_some();
    let board_ready = session
        .board
        .as_ref()
        .map(|board| {
            !board.base.paused && !board.is_plant_in_cursor() && board.cursor_tool.is_none()
        })
        .unwrap_or(false);
    if session.scene != Scene::Playing || dialog_open || !board_ready {
        session.board_tooltip.visible = false;
        return;
    }
    let Some(board) = session.board.as_ref() else {
        session.board_tooltip.visible = false;
        return;
    };
    let (x, y) = session.pointer;
    let Some(tip) = pvz_core::gameplay::seed_packet_tip(board, x, y) else {
        session.board_tooltip.visible = false;
        return;
    };
    let translate = |key: &str| store.strings().translate(key);
    let tooltip = &mut session.board_tooltip;
    // ref: 3282-3284 -- the board's packet tooltip carries no title
    tooltip.set_title("", metrics);
    tooltip.set_label(&translate(&tip.label_key), metrics);
    tooltip.set_warning_text(&translate(tip.warning_key), metrics);
    tooltip.center = false;
    tooltip.min_left = 0;
    tooltip.max_bottom = pvz_core::constants::BOARD_HEIGHT;
    // ref: 3559-3560 -- centred over the card, 70 px below the bank
    tooltip.x = (pvz_core::constants::SEED_PACKET_WIDTH - tooltip.width) / 2 + tip.packet_x;
    tooltip.y = tip.packet_y + 70;
    tooltip.visible = true;
}

/// ref: LawnApp::PlaySample / PlayFoley (LawnApp.cpp:1952-1966, 3203-3209) --
/// the shell drops the board's `PlaySample` / `PlayFoley` requests while the
/// active cut scene holds `mMuteSoundsForCutscene` (LoadIntroBoard, 1793).
fn board_sounds_muted(cutscene: Option<&Cutscene>) -> bool {
    cutscene.is_some_and(|cutscene| cutscene.mute_sounds_for_cutscene)
}

/// One tick of `CutScene::UpdateIntro` (CutScene.cpp:2232-2263).
///
/// The film is four cues over 1389 ticks: the board fills, the siren and the
/// music fade run under the logo, the screen flashes and the pool board is
/// panned across, and at `TimeIntro_End` the app drops the cinematic and starts
/// the real adventure. The C++ reaches that last step through
/// `PreNewGame(GAMEMODE_ADVENTURE, false)`, which is what `rebuild` does here.
fn tick_intro(session: &mut AppSession, events: &mut Vec<SceneEvent>) {
    use pvz_core::cutscene::IntroEvent;
    let Some(cutscene) = session.cutscene.as_mut() else {
        return;
    };
    // ref: 1392 -- the C++ defers the first cut-scene tick; the film's board
    // is loaded by its own t == 10 cue (LoadIntroBoard, 2236-2239). The
    // board's own board_update_counter advances in Board::update below.
    let mut time = cutscene.cutscene_time;
    if cutscene.pre_updating_board {
        return;
    }
    let mut cues = Vec::new();
    pvz_core::cutscene::update_intro(&mut time, &mut cues);
    cutscene.cutscene_time = time;
    // ref: 2234 -- the board pans from +100 to -100 over the film
    let board_x = pvz_core::cutscene::intro_board_x(time);
    if let Some(board) = session.board.as_mut() {
        board.offset_x = board_x;
    }
    let mut rebuild = false;
    for cue in cues {
        match cue {
            // ref: 2236-2239 -> 1790-1846 -- the film's board loads at t == 10:
            // ClearUpsellBoard, plant the garden and the horde, then pre-update
            // 100 ticks with mPreUpdatingBoard set (1840-1845).
            IntroEvent::LoadBoard => {
                clear_upsell_board(session);
                // ref: 1793 -- mMuteSoundsForCutscene = true for the rest of the
                // film; the cut scene's destructor (125) clears it when this
                // cut scene goes away, which the port gets for free by keeping
                // the flag on the Cutscene
                if let Some(cutscene) = session.cutscene.as_mut() {
                    cutscene.mute_sounds_for_cutscene = true;
                }
                if let Some(board) = session.board.as_mut() {
                    load_intro_board(board);
                    // ref: 1840-1845 -- mPreUpdatingBoard wraps the 100 updates
                    // so a nested CutScene::Update is skipped (1374)
                    if let Some(cutscene) = session.cutscene.as_mut() {
                        cutscene.pre_updating_board = true;
                    }
                    for _ in 0..100 {
                        board.update(false);
                    }
                    if let Some(cutscene) = session.cutscene.as_mut() {
                        cutscene.pre_updating_board = false;
                    }
                }
                session.drain_board_player_coins();
            }
            // ref: 2253-2258 -- SOUND_SIREN with the mute flag lifted
            IntroEvent::PlaySiren => events.push(SceneEvent::Sound("SOUND_SIREN")),
            // ref: 2240-2243 -- `mMusic->FadeOut(250)`
            IntroEvent::FadeOutMusic => events.push(SceneEvent::MusicFadeOut(250)),
            // ref: 2244-2252 -- PARTICLE_SCREEN_FLASH at TimeIntro_LogoEnd
            IntroEvent::LogoEndFlash => {
                session.spawn_screen_flash();
                events.push(SceneEvent::Sound("SOUND_HUGE_WAVE"));
            }
            // ref: 2259-2262 -- PreNewGame(GAMEMODE_ADVENTURE, false)
            IntroEvent::StartAdventure => rebuild = true,
        }
    }
    // ref: Board::Update (5693-5805) -- the C++ ticks the whole board every
    // frame, the cinematic included: the pool lawn's plants keep swaying and
    // the horde (from_wave 0, on board) stays still outside SCENE_PLAYING
    // (Zombie.cpp:4318). This is the outer update after CutScene::Update.
    if !rebuild {
        // ref: LawnApp::PlaySample (3205) -- the film's mMuteSoundsForCutscene
        // drops the garden's queued foley instead of replaying it later
        let muted = board_sounds_muted(session.cutscene.as_ref());
        if let Some(board) = session.board.as_mut() {
            // ref: 5651 -- ShouldRunUpsellBoard() is true for GAMEMODE_INTRO
            // (2312-2315), so the C++ runs the whole UpdateGame on the film's
            // board, main_counter included; Board::update checks that gate.
            board.update(false);
            if muted {
                board.pending_sounds.clear();
            } else {
                for sound in board.pending_sounds.drain(..) {
                    events.push(SceneEvent::Sound(sound));
                }
            }
        }
        session.drain_board_player_coins();
    }
    if rebuild {
        session.game_mode = GameMode::GamemodeAdventure;
        session.level = session.player.as_ref().map(|p| p.level).unwrap_or(1);
        session.pre_new_game_with(false);
    }
}

impl AppSession {
    /// ref: `LawnApp::AddPvzpParticle` (LawnApp.cpp:2306-2315) -- spawn one
    /// system from its `ParticleEffect` file.
    ///
    /// Returns the system's id (the C++ `ParticleSystemID`), or `None` when the
    /// definitions do not carry that effect (a pak without the file, or a
    /// definition that failed to parse).
    pub fn spawn_particle(
        &mut self,
        effect: pvz_particle::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) -> Option<u32> {
        // ref: `PvzpParticleHolder::AllocParticleSystem` (1294-1298) -- the
        // file named by `gLawnParticleArray[effect]` is the system's definition
        let path = pvz_particle::effect_path(effect)?;
        let definition = self.particle_defs.get(&path.to_ascii_lowercase())?.clone();
        self.particles.add_system(
            effect,
            definition,
            x,
            y,
            render_order,
            pvz_particle::holder::DETERMINISTIC_SYSTEM_SALT,
        )
    }

    /// ref: CutScene.cpp:2247 -- the opening cinematic's white flash, spawned at
    /// (400, 300) on the top render layer when the logo reaches full size.
    fn spawn_screen_flash(&mut self) {
        let order = pvz_core::board::Board::make_render_order(
            pvz_core::enums::RenderLayer::RenderLayerTop,
            0,
            0,
        );
        self.spawn_particle(
            pvz_particle::ParticleEffect::ParticleScreenFlash,
            400.0,
            300.0,
            order,
        );
    }

    /// Register one parsed definition (the shell feeds the pak's contents in).
    pub fn set_particle_definition(
        &mut self,
        path: &str,
        definition: pvz_particle::ParticleDefinition,
    ) {
        self.particle_defs
            .insert(path.to_ascii_lowercase(), definition);
    }

    /// Load every `particles/*.xml` the effects table names from a resource
    /// source (the pak plus the resource folder).
    ///
    /// ref: `PvzpParticleLoadDefinitions` (PvzpParticle.cpp:203-222) -- the C++
    /// loads all of them at startup; the port parses the files it finds, so a
    /// partial pak still boots.
    pub fn load_particle_definitions(&mut self, source: &pvz_asset::ResourceSource<'_>) -> usize {
        // the pak-plus-folder reader is the `ImageSource` trait's; the particle
        // XMLs come through the same path the sprite lookup uses
        use pvz_asset::ImageSource as _;
        let mut loaded = 0;
        for path in pvz_particle::holder::EFFECT_FILES {
            let Some(bytes) = source.image_bytes(path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            match pvz_particle::def::parse_definition(&text) {
                Ok(definition) => {
                    self.set_particle_definition(path, definition);
                    loaded += 1;
                }
                Err(err) => tracing::warn!(path, %err, "could not parse a particle definition"),
            }
        }
        loaded
    }

    /// One tick of every live particle system.
    /// // ref: `PvzpParticleSystem::Update` (737-752), driven from `Board::Update`
    pub fn update_particles(&mut self) -> bool {
        self.sync_pool_sparkly_freeze();
        if self.particles.is_empty() {
            return false;
        }
        self.particles.update();
        true
    }

    /// ref: `LawnApp::mPoolEffect->mPoolCounter++` (Board.cpp:5772-5775) --
    /// the water only animates while the stage has a pool, nothing is frozen
    /// by an Ice-shroom, the zombies-won cut scene is not up, a survival
    /// repick is not running and the board is not time-stopped.
    ///
    /// Also spawns the persistent `PARTICLE_POOL_SPARKLY` system once per
    /// `BACKGROUND_3_POOL` board (Board.cpp:5776-5781).
    pub fn update_pool_effect(&mut self) {
        let Some(board) = self.board.as_ref() else {
            return;
        };
        // ref: Board::Update (5712-5718) -- the paused board returns before
        // the pool clock and its sparkly spawner, so the water freezes too.
        if board.base.paused {
            return;
        }
        let has_pool = board.stage.has_pool();
        let ice_trapped = board.base.ice_trap_counter != 0;
        let time_stopped = board.base.time_stop_counter > 0;
        let background = board.base.background;
        let sparkly_id = board.base.pool_sparkly_particle_id;
        let sparkly_pending = board
            .pending_particles
            .iter()
            .any(|request| request.effect == pvz_core::enums::ParticleEffect::ParticlePoolSparkly);
        let survival_repick = pvz_core::cutscene::is_survival_repick(
            board.is_survival_mode(),
            board.challenge.survival_stage,
            self.scene == Scene::LevelIntro,
        );
        let zombies_won = self.scene == Scene::ZombiesWon;
        if has_pool && !ice_trapped && !zombies_won && !survival_repick && !time_stopped {
            self.pool_effect.advance();
        }
        // ref: 5776-5781 -- only the day pool backdrop gets the sparkles
        if background == pvz_core::enums::BackgroundType::Background3Pool
            && sparkly_id == 0
            && !sparkly_pending
            && !time_stopped
        {
            if let Some(board) = self.board.as_mut() {
                let order = pvz_core::board::Board::make_render_order(
                    pvz_core::enums::RenderLayer::RenderLayerGround,
                    2,
                    0,
                );
                board.add_particle(
                    pvz_core::enums::ParticleEffect::ParticlePoolSparkly,
                    450.0,
                    295.0,
                    order,
                );
            }
        }
    }

    /// ref: Board::Update (5658-5668) + Board::FreezeEffectsForCutscene
    /// (1222-1236) -- the pool sparkly particles pause while the pool is
    /// ice-trapped and during the zombies-won cut scene, and resume when the
    /// trap counter reaches zero.
    fn sync_pool_sparkly_freeze(&mut self) {
        let Some(board) = self.board.as_ref() else {
            return;
        };
        let id = board.base.pool_sparkly_particle_id;
        if id == 0 {
            return;
        }
        let frozen = board.base.ice_trap_counter != 0 || self.scene == Scene::ZombiesWon;
        self.particles.set_dont_update(id, frozen);
    }

    /// Turn the logic's queued `AddPvzpParticle` calls into real systems.
    ///
    /// // ref: `LawnApp::AddPvzpParticle` (LawnApp.cpp:2306-2315) -- the C++
    /// spawns inside the logic call; the port queues the request on the board
    /// and the shell, which owns the definitions, spawns it here.
    pub fn drain_particle_requests(&mut self) -> usize {
        let Some(board) = self.board.as_mut() else {
            return 0;
        };
        if board.pending_particles.is_empty() && board.pending_particle_detaches.is_empty() {
            return 0;
        }
        let requests = std::mem::take(&mut board.pending_particles);
        let detaches = std::mem::take(&mut board.pending_particle_detaches);
        let count = requests.len();
        for request in requests {
            let spawned =
                self.spawn_particle(request.effect, request.x, request.y, request.render_order);
            // ref: Zombie::OverrideParticleScale (Zombie.cpp:3342-3348) --
            // dropped heads, arms and the pool seaweed draw at the zombie's
            // own scale (0.8 dancer pair, 0.5 Little Trouble).
            if let Some(system_id) = spawned {
                if request.scale_override != 1.0 {
                    self.particles.override_scale(system_id, request.scale_override);
                }
                // ref: Zombie::DropHead 3618-3630 -- the snorkel / dolphin rider
                // dropped head overrides the particle art with its own head
                if let Some(image) = request.image_override {
                    self.particles.override_image(system_id, image);
                }
            }
            // ref: Board.cpp:5779-5780 -- the persistent pool sparkly particle
            // handle is stored on the board (`mPoolSparklyParticleID`)
            if request.effect == pvz_particle::ParticleEffect::ParticlePoolSparkly {
                if let (Some(id), Some(board)) = (spawned, self.board.as_mut()) {
                    board.base.pool_sparkly_particle_id = id;
                }
            }
            // ref: AttachParticle -- remember which system this handle owns
            if let (Some(attachment), Some(id)) = (request.attachment, spawned) {
                self.particle_attachments
                    .push((attachment, request.effect, id));
            }
            // ref: Reanimation::AttachParticleToTrack (Reanimator.cpp:1011-1019)
            // -- a track-attached system follows its zombie's body reanimation
            if let (Some(track), Some(system_id)) = (request.track, spawned) {
                self.particle_tracks.push(ParticleTrackAttachment {
                    system_id,
                    zombie_index: track.zombie_index,
                    track: track.track,
                    offset_x: track.offset_x,
                    offset_y: track.offset_y,
                });
            }
        }
        for detach in detaches {
            // ref: AttachmentDetachCrossFadeParticleType (Attachment.cpp:792-843)
            // -- with no cross-fade name the C++ kills the system outright
            // (ParticleSystemDie), so the arrow blinks out instead of playing
            // its remaining loop.
            let current = std::mem::take(&mut self.particle_attachments);
            let mut keep = Vec::with_capacity(current.len());
            for (attachment, effect, id) in current {
                if attachment == detach.attachment && effect == detach.effect {
                    self.particles.die_by_id(id);
                } else {
                    keep.push((attachment, effect, id));
                }
            }
            self.particle_attachments = keep;
        }
        // a system that ended on its own leaves its row behind; drop those so
        // the list does not grow for the whole level
        if !self.particle_attachments.is_empty() {
            let live: Vec<u32> = self.particles.systems().iter().map(|s| s.id).collect();
            self.particle_attachments
                .retain(|(_, _, id)| live.contains(id));
        }
        count
    }

    /// ref: AttachmentDie (Attachment.cpp:884-896) -- every system the board
    /// attached to a GameObject dies with it. The C++ reaches this through its
    /// attachment bookkeeping when the board is torn down; the port clears the
    /// list when the board goes away, so the next level cannot inherit the
    /// previous one's arrows and glows.
    pub fn clear_particle_attachments(&mut self) {
        for (_, _, id) in std::mem::take(&mut self.particle_attachments) {
            self.particles.die_by_id(id);
        }
        // ref: Reanimation::ReanimationDie (Reanimator.cpp:1098-1111) --
        // every track attachment dies with its reanimation, taking the
        // track-attached particle systems with it
        for attachment in std::mem::take(&mut self.particle_tracks) {
            self.particles.die_by_id(attachment.system_id);
        }
    }

    /// Move every track-attached particle system onto its zombie reanimation
    /// track for the current animation frame.
    ///
    /// // ref: Reanimation::Update (Reanimator.cpp:516-521) +
    /// GetAttachmentOverlayMatrix (1021-1034) + Attachment::SetMatrix
    /// (Attachment.cpp) -- an attachment's position is the track's current
    /// transformed base-pose point, with the reanimation's overlay matrix
    /// applied. `AttachmentOverlayMatrix` already implements that product on
    /// the reanimation side.
    pub fn sync_particle_tracks(&mut self, assets: &mut crate::assets::AssetStore) {
        if self.particle_tracks.is_empty() {
            return;
        }
        let Some(board) = self.board.as_ref() else {
            for attachment in std::mem::take(&mut self.particle_tracks) {
                self.particles.die_by_id(attachment.system_id);
            }
            return;
        };
        let board_offset = board.offset_x as f32;
        let main_counter = board.base.main_counter as i32;
        let mut keep = Vec::with_capacity(self.particle_tracks.len());
        for attachment in std::mem::take(&mut self.particle_tracks) {
            if !self.particles.has_system(attachment.system_id) {
                continue;
            }
            let Some(zombie) = board.zombies.get_at(attachment.zombie_index) else {
                // the zombie slot is gone: its reanimation died, so the
                // track-attached system dies with it (ReanimationDie 1098-1111)
                self.particles.die_by_id(attachment.system_id);
                continue;
            };
            if zombie.dead {
                // ref: Zombie::DieNoLoot (Zombie.cpp:7419-7426) removes the
                // body reanimation; the seaweed must vanish with the body
                // instead of staying painted on the lawn
                self.particles.die_by_id(attachment.system_id);
                continue;
            }
            // the body placement is the same one the draw path uses: the
            // reanimation overlay matrix is translation(x + board offset, y)
            // with the entity's scale
            let item = pvz_ui::entity_draw::RenderItem {
                z: 0,
                kind: pvz_ui::entity_draw::RenderItemKind::Zombie,
                index: attachment.zombie_index,
                boss_part: 0,
            };
            let Some(place) =
                pvz_ui::entity_draw::placement_for(board, &item, main_counter)
            else {
                keep.push(attachment);
                continue;
            };
            let Some(path) = place.reanim else {
                keep.push(attachment);
                continue;
            };
            let tag = format!("zombie:{}", attachment.zombie_index);
            let key = format!("{}#{}", path, tag);
            if assets.reanim_instance_by_key(&key).is_none() {
                // the draw path has not created the instance yet (the zombie
                // was just spawned); seed it with the idle layer so the track
                // matrices are usable this very tick
                assets.reanim_instance(
                    path,
                    &tag,
                    "anim_idle",
                    pvz_reanim::ReanimLoopType::Loop,
                    12.0,
                );
            }
            let mut overlay = pvz_reanim::Matrix3::translation(place.x + board_offset, place.y);
            overlay.m00 = place.scale_x;
            overlay.m11 = place.scale_y;
            let Some(reanim) = assets.reanim_instance_by_key(&key) else {
                continue;
            };
            reanim.overlay_matrix = overlay;
            let Some(track_index) = reanim.find_track_index(attachment.track) else {
                keep.push(attachment);
                continue;
            };
            // ref: AttachParticleToTrack 1015-1018 -- the stored point is the
            // offset pushed through the track's base-pose matrix
            let base = reanim
                .get_track_base_pose_matrix(track_index)
                .apply(attachment.offset_x, attachment.offset_y);
            let matrix = reanim.attachment_overlay_matrix(track_index);
            let (world_x, world_y) = matrix.apply(base.0, base.1);
            // particle systems live in board space; draw_particles adds the
            // board offset again, so take it out of the reanimation's world x
            self.particles.move_system_to(
                attachment.system_id,
                world_x - board_offset,
                world_y,
            );
            keep.push(attachment);
        }
        self.particle_tracks = keep;
    }
}

/// The scene machine's transitions.
pub fn apply_exit(session: &mut AppSession, exit: SceneExit, events: &mut Vec<SceneEvent>) {
    match exit {
        SceneExit::None => {}
        SceneExit::TitleDone => {
            // ref: LawnApp::LoadingCompleted (1726-1734) -- the title widget is
            // removed (and later deleted), taking its sprouts with it
            session.title_reanims.clear();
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
            // ref: a returning TitleScreen runs MusicTitleScreenInit again on
            // its first draw (TitleScreen.cpp:228). The port fires the title
            // tune once per stay (the title_music_started latch); reset it here
            // so a return re-triggers the title theme.
            session.title_music_started = false;
        }
        SceneExit::IntroFinished => {
            // ref: CutScene::Update (1441) -- RemoveCutsceneZombies: the street
            // preview is a prop, so it leaves with the cut scene instead of
            // walking onto the lawn
            session.remove_cutscene_zombies();
            session.cutscene_reanims.clear();
            // ref: CutScene::Update (1444-1445) -- the intro keeps the menu
            // button hidden and StartPlaying un-hides it
            session.menu_button_visible = true;
            session.menu_button_disabled = false;
            // ref: Board::Board (205-211) -- the zen board's shop plate
            session.store_button_visible =
                session.game_mode == GameMode::GamemodeChallengeZenGarden;
            session.store_button_disabled = false;
            // ref: CutScene.cpp 1442-1445 + ZenGarden.cpp 1075-1076/1805-1806 --
            // during the zen tutorial both plates stay hidden: the menu comes
            // back (disabled) when Dave finishes the intro, the shop plate when
            // the lesson reaches the visit-store step, the menu plate when the
            // fertilize lesson completes
            if session.game_mode == GameMode::GamemodeChallengeZenGarden
                && session.zen_tutorial
            {
                session.menu_button_visible = false;
                session.menu_button_disabled = true;
                session.store_button_visible = false;
                session.store_button_disabled = true;
            }
            session.start_playing();
        }
        SceneExit::SeedsChosen => {
            // ref: CutScene::EndSeedChooser + StartPlaying
            if let Some(cutscene) = session.cutscene.as_mut() {
                cutscene.end_seed_chooser();
            }
            // ref: LawnApp::StartPlaying (366-371) -- KillSeedChooserScreen.
            // The chooser used to stay alive here, so the next level's
            // SeedChoosing frame drew the *previous* selection instead of the
            // fresh grid and the player could not pick its seeds.
            session.chooser = None;
            session.scene = Scene::LevelIntro;
        }
        SceneExit::OverlayClosed => {
            session.scene = Scene::Selector;
            session.scene_age = 0;
            session.sync_selector();
        }
        SceneExit::ZombiesWonDone => {
            // ref: GameOverDialog::ButtonDepress (LawnDialog.cpp:489-517) --
            // the main-menu button kills the board and shows the selector
            session.board = None;
            session.cutscene = None;
            session.board_result = pvz_core::enums::BoardResult::BoardresultQuit;
            session.scene = Scene::Selector;
            session.scene_age = 0;
            session.sync_selector();
        }
        SceneExit::AwardDone => {
            session.leave_award_screen(events);
        }
    }
    let _ = events;
}

/// Map a core `GameEvent` to the sample id the shell plays.
///
/// // ref: the PlaySample/PlayFoley calls in Board.cpp:5227 (SOUND_AWOOGA),
/// 5231 (SOUND_SIREN), 5245 (SOUND_FINALWAVE), 8479/8483 (SOUND_BUZZER),
/// Zombie.cpp:7111 (SOUND_GULP), 7133 (SOUND_GULP), 4833 (FOLEY_FLOOP),
/// 6986 (SOUND_MINDCONTROLLED) and Board.cpp:2055 (FOLEY_PLANT).
pub fn game_event_sound(event: pvz_core::gameplay::GameEvent) -> Option<&'static str> {
    use pvz_core::gameplay::GameEvent;
    match event {
        GameEvent::WaveStart => Some("SOUND_AWOOGA"),
        GameEvent::FlagWave => Some("SOUND_SIREN"),
        // ref: Board.cpp:5280 -- the huge-wave warning sample
        GameEvent::HugeWave => Some("SOUND_HUGE_WAVE"),
        // ref: Board.cpp:5220 -- the FINAL WAVE banner is a reanimation, not a
        // sample; the shell spawns it from the event instead
        GameEvent::FinalWaveBanner => None,
        GameEvent::FinalWave => Some("SOUND_FINALWAVE"),
        GameEvent::OutOfMoney => Some("SOUND_BUZZER"),
        GameEvent::PlantEaten => Some("SOUND_GULP"),
        GameEvent::ZombieEaten => Some("SOUND_GULP"),
        GameEvent::Floop => Some("FOLEY_FLOOP"),
        GameEvent::MindControl => Some("SOUND_MINDCONTROLLED"),
        GameEvent::Planted => Some("FOLEY_PLANT"),
    }
}

/// What a click during the level intro belongs to.
///
/// // ref: Board::MouseDown (4401-4404) -> CutScene::MouseDown (1652-1669) --
/// the click first advances Dave's box, and when no line is pending it falls
/// through to the board. That fall-through is what lets the player dig during
/// the adventure 1-5 shovel tutorial, so the two must not be exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntroClick {
    /// a line is on screen: the click advances (or ends) it
    DaveDialog,
    /// the board owns it (the shovel tutorial is the only interactive part
    /// of the intro)
    Board,
    /// nothing in the intro answers this click yet
    None,
}

/// What the shell must apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneEvent {
    /// the board enters gameplay
    StartPlaying,
    /// a music change (IntroMusic / MakeSureMusicIsPlaying)
    MusicChange(&'static str),
    /// a track-based music change: start the tune's multi-layer music
    Tune(MusicTune),
    /// ref: MakeSureMusicIsPlaying -- keep the named tune playing, restarting
    /// only when another tune (or none) is on. The selector and its store /
    /// almanac returns use it to hold the title theme (GameSelector.cpp:283,
    /// 1237, 1243).
    EnsureTune(MusicTune),
    /// ref: mApp->WriteCurrentUserConfig()
    PersistProfile,
    /// a one-shot sound the level end / win fanfare plays
    Sound(&'static str),
    /// ref: CheckForGameEnd's ShowAwardScreen -- the level note is up
    ShowAward,
    /// ref: KillBoard + ShowGameSelector -- the level (and its board) are gone
    LeaveBoard,
    /// ref: CutScene.cpp:1202-1224 -- FOLEY_DIGGER + the REANIM_SODROLL pair
    SodRollStarted,
    /// ref: CutScene.cpp:1226-1229 -- StopFoley(FOLEY_DIGGER)
    SodRollEnded,
    /// ref: CutScene.cpp:1306-1314 -- SOUND_READYSETPLANT + the banner
    ReadySetPlant,
    /// ref: Music::FadeOut (Music.cpp:394-401) -- fade the main stream out
    /// over this many logic updates, then StopAllMusic. The durations come from
    /// CutScene.cpp: FadeOut(150) at the banner, FadeOut(200) for the no-banner
    /// levels and FadeOut(250) at the intro's TimeIntro_FadeOut.
    MusicFadeOut(i32),
    /// ref: CutScene.cpp:1244-1247 -- PlaceLawnItems at the pan-left start
    PlaceLawnItems,
    /// ref: AnimateBoard (1117-1122) -- `mApp->CrazyDaveTalkIndex(index)`. The
    /// session cannot look the line up (no string table), so the shell starts
    /// it.
    DaveTalk(i32),
}

/// ref: ButtonDepress (GameSelector.cpp:1176-1258) -- the non-adventure
/// doors. Returns `true` when the click changed the scene.
pub fn selector_button_clicked(
    session: &mut AppSession,
    button: pvz_ui::selector::SelectorButton,
    events: &mut Vec<SceneEvent>,
) -> bool {
    use pvz_ui::selector::SelectorButton;
    // ref: 1181-1195 -- a dimmed mode answers with the "[MODE_LOCKED]" note
    if let Some(body) = locked_mode_body(&session.selector, button) {
        session.open_mode_locked(body);
        return true;
    }
    match button {
        // ref: 1227-1240 -- the store overlay (the tree-of-wisdom shortcut
        // needs the store batch)
        SelectorButton::Store => {
            if session.store.is_none() {
                session.store = Some(pvz_ui::store::StoreScreen::new(
                    session,
                    pvz_ui::store::StoreIntro::None,
                ));
            }
            session.store_parent = Some(Scene::Selector);
            session.scene = Scene::Overlay(OverlayKind::Store);
            session.scene_age = 0;
            true
        }
        // ref: 1241-1244 -- the almanac dialog
        SelectorButton::Almanac => {
            session.open_almanac_dialog(pvz_core::enums::SeedType::SeedNone, -1);
            true
        }
        // ref: 1245-1250 -- the zen garden
        SelectorButton::ZenGarden => {
            // ref: 1245-1250 -- KillGameSelector, PreNewGame(zen, false), and
            // SetupForZenTutorial for the first-time lesson
            session.game_mode = GameMode::GamemodeChallengeZenGarden;
            session.pre_new_game();
            let facts = AppFacts {
                is_ice_demo: false,
                is_trial_stage_locked: session.trial_locked,
                has_finished_adventure: session.has_finished_adventure(),
                unlock_selector_cheat: session.cheat_keys,
            };
            if pvz_ui::selector::SelectorState::should_do_zen_tutorial_before_adventure(
                session.player.as_ref(),
                &facts,
            ) {
                session.setup_for_zen_tutorial(events);
            }
            true
        }
        // ref: 1221-1223 -- options
        SelectorButton::Options => {
            session.scene = Scene::Overlay(OverlayKind::Options);
            true
        }
        // ref: 1217-1220 -- the help note (ShowAwardScreen(AWARD_HELP_ZOMBIENOTE))
        SelectorButton::Help => {
            session.open_help_note();
            // ref: AwardScreen.cpp:245-250 -- the help note is a paper note:
            // StopAllMusic + FOLEY_PAPER.
            events.push(SceneEvent::MusicChange("STOP_MUSIC"));
            events.push(SceneEvent::Sound("FOLEY_PAPER"));
            true
        }
        // ref: the trophy pedestal's achievement list
        SelectorButton::Achievements => {
            session.achievements = Some(pvz_ui::achievements::AchievementsList::default());
            session.scene = Scene::Overlay(OverlayKind::Achievements);
            true
        }
        // ref: 929-930 / 1251-1256 -- the zombatar editor
        SelectorButton::Zombatar => {
            session.zombatar = Some(pvz_ui::zombatar_screen::ZombatarScreen::default());
            session.scene = Scene::Overlay(OverlayKind::Zombatar);
            true
        }
        // ref: 1214-1216 -- the quit confirm box
        SelectorButton::Quit => {
            session.open_quit_confirm();
            true
        }
        // ref: 1224-1226 -- the "change user" wood sign
        SelectorButton::ChangeUser => {
            session.open_user_dialog();
            true
        }
        // ref: 1202-1213 -- the three mode doors open the challenge screen
        SelectorButton::Minigame => {
            session.open_challenge(ChallengePage::ChallengePageChallenge);
            true
        }
        SelectorButton::Puzzle => {
            session.open_challenge(ChallengePage::ChallengePagePuzzle);
            true
        }
        SelectorButton::Survival => {
            session.open_challenge(ChallengePage::ChallengePageSurvival);
            true
        }
        other => {
            tracing::debug!(?other, "selector door");
            false
        }
    }
}

impl AppSession {
    /// The facts the challenge rules read. // ref: the `mApp->` reads in
    /// ChallengeScreen.cpp:254-391
    pub fn challenge_facts(&self) -> pvz_core::challenge_defs::ChallengeFacts<'_> {
        pvz_core::challenge_defs::ChallengeFacts {
            profile: self.player.as_ref(),
            has_finished_adventure: self
                .player
                .as_ref()
                .map(|p| p.finished_adventure > 0)
                .unwrap_or(false),
            is_trial_stage_locked: self.trial_locked,
            game_mode: self.game_mode,
            in_level_intro: self.scene == Scene::LevelIntro,
            cheat_enable_challenges: self.cheat_keys,
        }
    }

    /// ref: `LawnApp::ShowChallengeScreen` (506-514) -- the three mode doors
    /// replace the selector with the challenge screen.
    pub fn open_challenge(&mut self, page: pvz_core::enums::ChallengePage) {
        let mut screen = pvz_ui::challenge_screen::ChallengeScreen::new(page);
        // ref: 186-208 -- a page with a fresh unlock shakes its lock
        let facts = self.challenge_facts();
        if let Some(profile) = self.player.as_ref() {
            let is_izombie = page == pvz_core::enums::ChallengePage::ChallengePagePuzzle
                && profile.has_new_izombie != 0
                && profile.has_new_scary_potter == 0;
            let has_new = match page {
                pvz_core::enums::ChallengePage::ChallengePageSurvival => {
                    profile.has_new_survival != 0
                }
                pvz_core::enums::ChallengePage::ChallengePageChallenge => {
                    profile.has_new_mini_game != 0
                }
                pvz_core::enums::ChallengePage::ChallengePagePuzzle => {
                    profile.has_new_scary_potter != 0 || profile.has_new_izombie != 0
                }
                _ => false,
            };
            if has_new {
                screen.set_unlock_challenge_index(&facts, is_izombie);
            }
        }
        self.challenge = Some(screen);
        self.scene = Scene::Overlay(OverlayKind::Challenge);
        self.scene_age = 0;
    }

    /// ref: `LawnApp::ConfirmQuit` (1770-1777) -- `[QUIT_HEADER]` /
    /// `[QUIT_MESSAGE]` with an OK/Cancel pair.
    pub fn open_quit_confirm(&mut self) {
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            QUIT_DIALOG_ID,
            "[QUIT_HEADER]",
            "[QUIT_MESSAGE]",
            "",
            pvz_ui::dialog::ButtonMode::OkCancel,
        );
        // ref: LawnApp::ConfirmQuit (1775) -- only the YES plate is
        // relabelled, to [QUIT_BUTTON] ("Quit"); the NO plate keeps the
        // Dialog default literal "CANCEL". The port showed OK / CANCEL, so the
        // box did not read as the quit prompt at all.
        dialog.button_labels = Some(("[QUIT_BUTTON]".to_string(), Some("CANCEL".to_string())));
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::Quit,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: `LawnApp::LawnMessageBox(DIALOG_MESSAGE, "[MODE_LOCKED]", ...)`
    /// (GameSelector.cpp:1181-1195) -- the locked-mode note.
    pub fn open_mode_locked(&mut self, body: &str) {
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            MESSAGE_DIALOG_ID,
            "[MODE_LOCKED]",
            body,
            "[DIALOG_BUTTON_OK]",
            pvz_ui::dialog::ButtonMode::Footer,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::Dismiss,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: GameSelector.cpp:853-865 -- the one-shot "[ADVENTURE_COMPLETE_*]"
    /// note, shown the first time the selector lands after the final level.
    ///
    /// Returns `true` when the note was raised (the caller clears the flag).
    pub fn take_selector_message(&mut self) -> bool {
        if !self.pending_selector_message {
            return false;
        }
        // ref: 855-856 -- the flag clears and the profile is written back
        self.pending_selector_message = false;
        if let Some(player) = self.player.as_mut() {
            player.needs_message_on_game_selector = 0;
        }
        self.persist_player();
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            MESSAGE_DIALOG_ID,
            "[ADVENTURE_COMPLETE_HEADER]",
            "[ADVENTURE_COMPLETE_BODY]",
            "[DIALOG_BUTTON_OK]",
            pvz_ui::dialog::ButtonMode::Footer,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::Dismiss,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
        true
    }

    /// Leave an overlay and go back to whatever opened it.
    ///
    /// // ref: the close paths of the five screens: `KillAlmanacDialog`
    /// (AlmanacDialog.cpp:643/675), `StoreScreen`'s Back button
    /// (StoreScreen.cpp:834-835), `KillNewOptionsDialog` (NewOptionsDialog.cpp:
    /// 1056-1069), `AwardScreen`'s menu/continue (AwardScreen.cpp:583-597) and
    /// the challenge screen's back arrow (ChallengeScreen.cpp:644-665). All of
    /// them end at the selector, which is what the port does here.
    pub fn close_overlay(&mut self) {
        // ref: ImitaterDialog is a dialog *over* the chooser (1010-1020), so
        // closing it goes back to the pick screen rather than the selector
        if self.scene == Scene::Overlay(OverlayKind::Imitater) {
            self.imitater_dialog = None;
            if let Some(chooser) = self.chooser.as_mut() {
                // drop the held-button frame the opening press latched
                chooser.mouse_held = false;
                self.scene = Scene::SeedChoosing;
                self.scene_age = 0;
                return;
            }
        }
        // ref: AwardScreen.cpp:529-559 -- the award's store/almanac interlude
        // resumes the adventure instead of returning to the selector
        if self.award_interlude {
            self.award_interlude = false;
            let level = self.player.as_ref().map(|p| p.level).unwrap_or(1);
            self.game_mode = GameMode::GamemodeAdventure;
            self.level = level;
            self.pre_new_game();
            return;
        }
        // ref: 610-618 -- the options box is a modal *over* whatever opened it.
        // The seed chooser's menu plate is a third opener: it runs inside the
        // level intro, so Back To Game has to come back to the pick screen
        // rather than drop the player out of the level.
        if self.options_from_chooser && self.chooser.is_some() {
            self.options_from_chooser = false;
            // ref: ModalClose -> Board::Pause(false) -- the chooser's menu box
            // paused the board too; closing it resumes (the audio half stayed
            // on through the intro, so the wake-up is idempotent).
            self.resume_board_from_menu();
            self.scene = Scene::SeedChoosing;
            self.scene_age = 0;
            return;
        }
        self.options_from_chooser = false;
        // ref: `LawnApp::DoNewOptions` (610-618) -- the options box is a modal
        // *over* whatever opened it: the selector's options door returns to the
        // selector, but the in-level menu button returns to the board. Always
        // going to the selector threw the player out of their level when they
        // hit Back To Game.
        let back_to_board = self.board.is_some() && self.options_from_board;
        // read the flag before clearing it, or the branch below never fires
        self.options_from_board = false;
        if back_to_board {
            // ref: KillDialog (LawnApp.cpp:1132-1135) -- killing the modal box
            // leaves only the board, so Board::Pause(false) resumes the game:
            // the foley and the background tune come back where they stopped.
            self.resume_board_from_menu();
            self.scene = Scene::Playing;
        } else {
            self.scene = Scene::Selector;
            self.sync_selector();
        }
        self.scene_age = 0;
    }

    /// The in-game menu's "Restart Level" plate.
    ///
    /// // ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:342-384)
    /// -- it asks `[RESTART_LEVEL_HEADER]` / `[RESTART_LEVEL_BODY]` first and
    /// only restarts on YES; the restart itself is `PreNewGame(mGameMode,
    /// false)` with `mBoardResult = BOARDRESULT_RESTART`.
    pub fn restart_level_confirmed(&mut self) {
        // ref: NewOptionsDialog.cpp:375-376 -- StopAllMusic + CancelPausedFoley
        // before the paused board is replaced.
        self.abandon_paused_board();
        self.close_overlay();
        // ref: LawnApp::FinishRestartConfirmDialog (992-1001) -- both boxes go
        self.continue_dialog = None;
        // ref: KillBoard (LawnApp.cpp:258-268) -- BOARDRESULT_RESTART erases the
        // mid-level save, so a restarted level starts fresh instead of resuming.
        self.delete_saved_game();
        self.board = None;
        self.cutscene = None;
        self.pre_new_game();
    }

    /// The in-game menu's "Main Menu" plate.
    ///
    /// // ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:318-340)
    /// -- `mBoardResult = BOARDRESULT_QUIT` then `DoBackToMain`.
    pub fn back_to_main_confirmed(&mut self) {
        // ref: LawnApp::DoBackToMain (585-586) -- StopAllMusic + CancelPausedFoley
        self.abandon_paused_board();
        self.board_result = pvz_core::enums::BoardResult::BoardresultQuit;
        self.leave_zen_board();
        // ref: LawnApp::DoBackToMain (585-590) -- stop the music, cancel the
        // paused foley, `WriteCurrentUserConfig()`, then kill the options box
        // and the board. The port has no music graph in the app yet, so the
        // audible half is logged; the profile is written for real.
        tracing::debug!("back to main: music stopped, FOLEY paused");
        self.persist_player();
        self.close_overlay();
        self.board = None;
        self.cutscene = None;
        self.scene = Scene::Selector;
        self.scene_age = 0;
        self.sync_selector();
    }

    /// The in-game menu's "View Almanac" plate.
    ///
    /// // ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:311-316)
    /// -- `DoAlmanacDialog(SEED_NONE, ZOMBIE_INVALID)`, which stacks over the
    /// options box. The port swaps the overlay and returns to Options on close.
    pub fn view_almanac_from_options(&mut self) {
        self.almanac_returns_to_options = true;
        self.open_almanac_dialog(pvz_core::enums::SeedType::SeedNone, -1);
    }

    /// Open a fresh almanac, optionally focused on a seed or zombie.
    ///
    /// // ref: LawnApp::DoAlmanacDialog (628-652) -- the C++ constructs a new
    /// dialog for every visit, then ShowPlant / ShowZombie when asked; the
    /// constructor asks for the seed-choosing tune unless the board is paused.
    pub fn open_almanac_dialog(&mut self, seed: pvz_core::enums::SeedType, zombie: i32) {
        let mut dialog = pvz_ui::almanac::AlmanacDialog::new();
        if seed != pvz_core::enums::SeedType::SeedNone {
            dialog.show_plant(seed);
        } else if zombie >= 0 {
            if let Ok(zombie_type) = pvz_core::enums::ZombieType::try_from(zombie) {
                if zombie_type != pvz_core::enums::ZombieType::ZombieInvalid {
                    dialog.show_zombie(zombie_type);
                }
            }
        }
        self.almanac = Some(dialog);
        self.scene = Scene::Overlay(OverlayKind::Almanac { seed, zombie });
        self.scene_age = 0;
        let paused = self
            .board
            .as_ref()
            .map(|board| board.base.paused)
            .unwrap_or(false);
        if !paused {
            // ref: AlmanacDialog.cpp:102-103 -- MakeSureMusicIsPlaying
            self.pending_music = Some("CHOOSE_YOUR_SEEDS");
        }
    }

    /// ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:342-384) --
    /// the restart prompt. YES restarts the level, NO returns to the menu.
    ///
    /// The header/body come from the mode (348-367) and the YES plate is
    /// relabelled [RESTART_LABEL] ("RESTART") with [DIALOG_BUTTON_CANCEL] on NO
    /// (369-371). The port always drew the adventure text and the generic
    /// YES / NO pair.
    pub fn open_restart_confirm(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (header, body) = restart_prompt_keys(self.game_mode);
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            CONFIRM_RESTART_DIALOG_ID,
            header,
            body,
            "",
            pvz_ui::dialog::ButtonMode::YesNo,
        );
        dialog.button_labels = Some((
            "[RESTART_LABEL]".to_string(),
            Some("[DIALOG_BUTTON_CANCEL]".to_string()),
        ));
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            // ref: 378-380 -- BOARDRESULT_RESTART + PreNewGame
            on_yes: DialogIntent::RestartLevel,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:318-340) --
    /// the main-menu prompt. `DoConfirmBackToMain` when the board has progress
    /// worth saving, the plain exit otherwise.
    pub fn open_back_to_main_confirm(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        // ref: LawnApp::DoConfirmBackToMain (593-608) -- the box uses the
        // LEAVE_GAME keys (not QUIT_*), and the buttons are relabelled
        // [LEAVE_BUTTON] / [DIALOG_BUTTON_CANCEL]. The port used [QUIT_HEADER]/
        // [QUIT_BODY], whose body key is absent from the pak -- the box drew a
        // bare "Quit" header and a `<Missing ...>` placeholder body.
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            CONFIRM_BACK_TO_MAIN_DIALOG_ID,
            "[LEAVE_GAME_HEADER]",
            "[LEAVE_GAME]",
            "",
            pvz_ui::dialog::ButtonMode::YesNo,
        );
        // ref: 605-606 -- the yes/no plates get the LEAVE / CANCEL labels
        dialog.button_labels = Some((
            "[LEAVE_BUTTON]".to_string(),
            Some("[DIALOG_BUTTON_CANCEL]".to_string()),
        ));
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::BackToMain,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: `LawnApp::DoUserDialog` (726-734) -- the profile picker.
    pub fn open_user_dialog(&mut self) {
        let current = self.player.as_ref().map(|p| p.name.clone());
        let mut dialog = pvz_ui::user_dialog::UserDialog::new(current.as_deref(), &self.profiles);
        dialog.layout(&pvz_ui::dialog::RoughFonts, (400, 300));
        self.user_dialog = Some(dialog);
        // ref: GameSelector.cpp:836-843 -- the selector only leaves
        // SELECTOR_NEW_USER once the create box is gone
        self.selector_new_user = false;
    }

    /// Whether the selector is still waiting for a first profile.
    ///
    /// // ref: `SelectorAnimState::SELECTOR_NEW_USER` (GameSelector.cpp:836-843,
    /// 868-874) -- with no `mPlayerInfo` the selector opens the create box and
    /// parks itself in SELECTOR_NEW_USER; it only moves on (and plays
    /// `anim_sign`) once `DIALOG_CREATEUSER` is gone.
    pub fn awaiting_new_user(&self) -> bool {
        self.player.is_none()
    }

    /// The per-tick half of SELECTOR_NEW_USER: with nobody playing and no box
    /// up, put the create box back on screen.
    ///
    /// // ref: GameSelector.cpp:868-874 -- the C++ keeps the state until
    /// `GetDialog(DIALOG_CREATEUSER) == nullptr`, then plays the sign. The port
    /// reopens the box instead of blocking the selector, so a cancel on a first
    /// run lands back on the box rather than on a selector nobody can use.
    pub fn ensure_new_user_dialog(&mut self) -> bool {
        if !self.awaiting_new_user() {
            self.selector_new_user = false;
            return false;
        }
        if self.new_user_dialog.is_some() || self.user_dialog.is_some() {
            return false;
        }
        self.selector_new_user = true;
        self.open_create_user_dialog();
        true
    }

    /// ref: `LawnApp::FinishNameError` (981-990) -- dismiss the warning and
    /// hand the focus back to the name field that raised it.
    pub fn open_name_error(&mut self, rename_mode: bool) {
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            if rename_mode {
                RENAME_NAME_ERROR_DIALOG_ID
            } else {
                CREATE_NAME_ERROR_DIALOG_ID
            },
            "[ENTER_YOUR_NAME]",
            "[USER_ERROR_MESSAGE]",
            "[DIALOG_BUTTON_OK]",
            pvz_ui::dialog::ButtonMode::Footer,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::Dismiss,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
        // the warning steals the focus, so a held OK must not complete on the
        // release that dismisses it
        if let Some(name_box) = self.new_user_dialog.as_mut() {
            name_box.release_buttons();
        }
    }

    /// ref: `LawnApp::LawnMessageBox(DIALOG_CREATEUSERERROR/…, "[NAME_CONFLICT]",
    /// "[ENTER_UNIQUE_PLAYER_NAME]", …)` (LawnApp.cpp:810-819, 957-966)
    pub fn open_name_conflict(&mut self, rename_mode: bool) {
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            if rename_mode {
                RENAME_NAME_ERROR_DIALOG_ID
            } else {
                CREATE_NAME_ERROR_DIALOG_ID
            },
            "[NAME_CONFLICT]",
            "[ENTER_UNIQUE_PLAYER_NAME]",
            "[DIALOG_BUTTON_OK]",
            pvz_ui::dialog::ButtonMode::Footer,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::Dismiss,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
        if let Some(name_box) = self.new_user_dialog.as_mut() {
            name_box.release_buttons();
        }
    }

    /// ref: `LawnApp::DoCreateUserDialog` (760-767)
    pub fn open_create_user_dialog(&mut self) {
        let mut dialog = pvz_ui::user_dialog::NewUserDialog::new(false, "");
        dialog.layout(&pvz_ui::dialog::RoughFonts, (400, 300));
        self.new_user_dialog = Some(dialog);
    }

    /// ref: `LawnApp::DoRenameUserDialog` (925-933)
    ///
    /// The C++ reads the old name back off the picker (`aUserDialog->GetSelName`,
    /// 949) when the box is answered; a scene machine cannot reach into another
    /// box that way, so the target is remembered here.
    pub fn open_rename_user_dialog(&mut self, name: &str) {
        let mut dialog = pvz_ui::user_dialog::NewUserDialog::new(true, name);
        dialog.layout(&pvz_ui::dialog::RoughFonts, (400, 300));
        self.new_user_dialog = Some(dialog);
        self.pending_user = Some(name.to_string());
    }

    /// ref: `ZombatarWidget::ShowMaxHeadsMessage` (471-475) -- the head list is
    /// full. The C++ passes raw English here (it has no `[KEY]`), so the box
    /// carries the same literal text.
    pub fn open_zombatar_limit(&mut self) {
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            MESSAGE_DIALOG_ID,
            "Zombatar Limit Reached",
            "This profile already has the maximum number of saved Zombatars.",
            "[DIALOG_BUTTON_OK]",
            pvz_ui::dialog::ButtonMode::Footer,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::Dismiss,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: `ZombatarWidget::MouseUp` (1414-1425) -- the delete confirm box.
    pub fn open_zombatar_delete_confirm(&mut self) {
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            ZOMBATAR_DELETE_DIALOG_ID,
            "[ZOMBATAR_DELETE_HEADER]",
            "[ZOMBATAR_DELETE_BODY]",
            "[ZOMBATAR_DELETE_BUTTON]",
            pvz_ui::dialog::ButtonMode::YesNo,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::DeleteZombatar,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// ref: `ZombatarWidget::DeleteCurrent` (572-602) -- drop the head the list
    /// is showing and clamp the cursor onto what is left.
    pub fn delete_current_zombatar(&mut self) {
        let index = self.zombatar.as_ref().map(|s| s.current_index).unwrap_or(0);
        let Some(player) = self.player.as_mut() else {
            return;
        };
        let mut heads = pvz_core::zombatar::ZombatarHeads {
            data: player.zombatar_data.clone(),
        };
        heads.delete_current(index);
        let count = heads.head_count() as i32;
        player.zombatar_data = heads.data;
        self.persist_player();
        if let Some(screen) = self.zombatar.as_mut() {
            screen.current_index = if count <= 0 { 0 } else { index.min(count - 1) };
            // ref: 1440-1442 -- an empty list drops back to the create sheet
            if count <= 0 {
                screen.change_state(pvz_ui::zombatar_screen::ZombatarState::Create);
            }
        }
    }

    /// ref: `LawnApp::DoConfirmDeleteUserDialog` (869-880)
    ///
    /// The C++ formats `DELETE_USER_WARNING` with the profile name through
    /// `GetFormattedString`; the port keeps the `%s` slot and fills it here so
    /// the rendered box reads the same as the original.
    pub fn open_delete_user_confirm(&mut self, name: &str) {
        let body = pvz_ui::user_dialog::localized(
            &|key: &str| key.to_string(),
            DELETE_USER_WARNING,
            DELETE_USER_WARNING_DEFAULT,
        )
        .replacen("%s", name, 1);
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            CONFIRM_DELETE_DIALOG_ID,
            "[ARE_YOU_SURE]",
            body,
            "",
            pvz_ui::dialog::ButtonMode::YesNo,
        );
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.pending_user = Some(name.to_string());
        self.dialog = Some(ModalDialog {
            dialog,
            on_yes: DialogIntent::DeleteUser,
            on_no: DialogIntent::Dismiss,
            store_step: None,
        });
    }

    /// Apply a modal box's answer. // ref: `LawnApp::ButtonDepress` (1791+)
    pub fn resolve_dialog(&mut self, result: pvz_ui::dialog::DialogResult) -> DialogIntent {
        let Some(modal) = self.dialog.take() else {
            return DialogIntent::None;
        };
        let intent = if result.is_yes() {
            modal.on_yes
        } else {
            modal.on_no
        };
        match intent {
            DialogIntent::SwitchUser => {
                if let Some(name) = self.pending_user.take() {
                    self.switch_user(&name);
                }
            }
            DialogIntent::DeleteUser => {
                if let Some(name) = self.pending_user.take() {
                    self.delete_user(&name);
                }
            }
            // ref: `WidgetManager::SetFocus` -- LawnApp::FinishConfirmDeleteUserDialog
            // (889) hands the focus back to the picker, so the box that was
            // under the confirm owns the pointer again. Its hover state has to
            // be re-derived instead of left over from the press that raised
            // the confirm, or Delete keeps painting its bright hover label.
            DialogIntent::Dismiss => {
                if let Some(dialog) = self.user_dialog.as_mut() {
                    dialog.release_buttons();
                }
                if let Some(dialog) = self.new_user_dialog.as_mut() {
                    dialog.release_buttons();
                }
            }
            DialogIntent::RenameUser => {
                if let Some(name) = self.pending_user.take() {
                    self.open_rename_user_dialog(&name);
                }
            }
            DialogIntent::DeleteZombatar => self.delete_current_zombatar(),
            DialogIntent::ZenSale { accepted } => {
                // ref: ZenGarden::MouseDownWithMoneySign (487-526) -- the
                // dialog's answer sells (or keeps) the plant; Dave leaves
                if let Some(board) = self.board.as_mut() {
                    pvz_core::zen_runtime::zen_confirm_sale(board, accepted);
                    if let Some(player) = self.player.as_mut() {
                        board.zen.save_to_player(player);
                    }
                    board.zen.dave_message_index = -1;
                }
                self.crazy_dave.leave();
                self.crazy_dave.message_index = -1;
                self.pending_user_write = true;
            }
            // ref: LawnApp::EndLevel (565-581) -- restart the same level
            DialogIntent::TryAgain => self.try_again(),
            // ref: NewOptionsDialog.cpp:378-380 -- BOARDRESULT_RESTART then
            // PreNewGame, which rebuilds the same level from scratch
            DialogIntent::RestartLevel => {
                self.board_result = pvz_core::enums::BoardResult::BoardresultRestart;
                self.restart_level_confirmed();
            }
            // ref: 336-338 -- BOARDRESULT_QUIT then DoBackToMain
            DialogIntent::BackToMain => self.back_to_main_confirmed(),
            // ref: GameOverDialog's main-menu plate -- KillBoard + selector
            DialogIntent::GameOverToMenu => {
                self.board = None;
                self.cutscene = None;
                self.scene = Scene::Selector;
                self.scene_age = 0;
                self.sync_selector();
            }
            DialogIntent::StoreAnswer { accepted } => {
                // ref: StoreScreen.cpp:958-1036 -- the answer is applied by the
                // shell's store host (main.rs) so its sounds, coins and Dave
                // lines actually reach the app; here we only report the intent.
                let _ = accepted;
            }
            _ => {}
        }
        intent
    }

    /// ref: `LawnApp::FinishUserDialog` (736-758) -- make `name` current.
    ///
    /// `ProfileMgr::GetProfile` loads the record's details as part of the
    /// lookup, so switching users really switches progress.
    pub fn switch_user(&mut self, name: &str) -> bool {
        if !self.profiles.iter().any(|p| p.eq_ignore_ascii_case(name)) {
            return false;
        }
        // ref: 743-752 -- `mProfileMgr->GetProfile(name)`, which loads details
        let info = match self.profile_store.as_mut() {
            Some(store) => match store.get_profile(name) {
                Some(info) => info,
                None => return false,
            },
            // no store (a headless test): fall back to a fresh record
            None => {
                let mut info = PlayerInfo::new();
                info.name = name.to_string();
                info
            }
        };
        self.pending_selector_message = info.needs_message_on_game_selector != 0;
        self.player = Some(info);
        self.sync_selector();
        self.init_achievements_for_player();
        true
    }

    /// ref: `LawnApp::FinishConfirmDeleteUserDialog` (882-923)
    pub fn delete_user(&mut self, name: &str) {
        let was_current = self
            .player
            .as_ref()
            .map(|p| p.name.eq_ignore_ascii_case(name))
            .unwrap_or(false);
        // ref: 901 -- `mProfileMgr->DeleteProfile(name)`, which also erases the
        // profile's user<N>.dat and every game save it owns
        match self.profile_store.as_mut() {
            Some(store) => {
                store.delete_profile(name);
                self.profiles = store.names();
            }
            None => self.profiles.retain(|p| !p.eq_ignore_ascii_case(name)),
        }
        if was_current {
            self.player = None;
            // ref: 905-910 -- the next profile in map order, else nobody
            let next = match self.profile_store.as_mut() {
                Some(store) => store.get_any_profile().map(|p| p.name),
                None => self.profiles.first().cloned(),
            };
            if let Some(next) = next {
                self.switch_user(&next);
            }
        }
        if let Some(dialog) = self.user_dialog.as_mut() {
            dialog.finish_delete_user();
        }
        self.sync_selector();
        // ref: 913-916 -- nobody left means the create box takes over, and the
        // selector parks in SELECTOR_NEW_USER until it is answered
        if self.player.is_none() {
            self.selector_new_user = true;
            self.open_create_user_dialog();
        }
    }

    /// ref: `LawnApp::FinishRenameUserDialog` (935-979)
    pub fn rename_user(&mut self, old: &str, new: &str) -> bool {
        if new.is_empty() {
            return false;
        }
        if self.profiles.iter().any(|p| p.eq_ignore_ascii_case(new)) {
            return false;
        }
        // ref: 954-969 -- `RenameProfile` then `Save`
        match self.profile_store.as_mut() {
            Some(store) => {
                if !store.rename_profile(old, new) {
                    return false;
                }
                self.profiles = store.names();
            }
            None => {
                let Some(slot) = self
                    .profiles
                    .iter_mut()
                    .find(|p| p.eq_ignore_ascii_case(old))
                else {
                    return false;
                };
                *slot = new.to_string();
            }
        }
        if let Some(player) = self.player.as_mut() {
            if player.name.eq_ignore_ascii_case(old) {
                player.name = new.to_string();
            }
        }
        if let Some(dialog) = self.user_dialog.as_mut() {
            dialog.finish_rename_user(new);
        }
        self.sync_selector();
        true
    }

    /// ref: `GameSelector::ClickedAdventure` (1126-1143) -- the trial replay
    /// rewind the confirm box gates.
    pub fn reset_adventure_for_replay(&mut self) {
        if let Some(player) = self.player.as_mut() {
            player.level = 24;
            player.finished_adventure = 0;
        }
        self.level = 24;
        self.sync_selector();
    }
}

/// How long the selector waits before the one-shot completion note.
///
/// `anim_open` runs 706 frames at rate 30 (GameSelector.cpp:295) and the sign
/// animation follows at the same rate (846); this is comfortably past both, so
/// the note never covers the slide-in.
pub const SELECTOR_SIGN_SETTLE_TICKS: i32 = 2600;

/// ref: the `Dialogs` ids the selector uses (ConstEnums.h:268-323)
pub const QUIT_DIALOG_ID: i32 = 13;
pub const MESSAGE_DIALOG_ID: i32 = 48;
/// ref: ConstEnums.h:299-304 -- DIALOG_USERDIALOG 29, DIALOG_CREATEUSER 30,
/// DIALOG_CONFIRMDELETEUSER 31, DIALOG_RENAMEUSER 32, and the two name-error
/// boxes that follow them. The three the user dialogs own are re-exported from
/// `pvz-ui` so the boxes and the shell cannot disagree about them.
pub use pvz_ui::user_dialog::{CREATE_USER_DIALOG_ID, RENAME_USER_DIALOG_ID, USER_DIALOG_ID};
pub const CONFIRM_DELETE_DIALOG_ID: i32 = 31;
pub const CREATE_NAME_ERROR_DIALOG_ID: i32 = 33;
pub const RENAME_NAME_ERROR_DIALOG_ID: i32 = 34;
/// ref: ConstEnums.h:322 -- DIALOG_ZOMBATAR_DELETE
pub const ZOMBATAR_DELETE_DIALOG_ID: i32 = 52;
/// ref: ConstEnums.h:287 -- DIALOG_GAME_OVER
pub const GAME_OVER_DIALOG_ID: i32 = 17;
/// ref: ConstEnums.h:292-293 -- DIALOG_CONFIRM_BACK_TO_MAIN 22 and
/// DIALOG_CONFIRM_RESTART 23. These are the in-game menu's two confirm boxes;
/// the port used DIALOG_MESSAGE for both.
pub const CONFIRM_BACK_TO_MAIN_DIALOG_ID: i32 = 22;
pub const CONFIRM_RESTART_DIALOG_ID: i32 = 23;
/// ref: ConstEnums.h:317 -- DIALOG_ZEN_SELL
pub const CONFIRM_ZEN_SELL_DIALOG_ID: i32 = 47;

/// ref: LawnApp.cpp:876 -- `GetFormattedString("DELETE_USER_WARNING", ...)`
pub const DELETE_USER_WARNING: &str = "[DELETE_USER_WARNING]";
pub const DELETE_USER_WARNING_DEFAULT: &str =
    "This will permanently remove '%s' from the player roster!";

/// The restart prompt's header/body for a mode.
///
/// // ref: `NewOptionsDialog::ButtonDepress` (NewOptionsDialog.cpp:348-367) --
/// puzzle, challenge and survival each ask their own question; everything else
/// falls back to the adventure level text. The C++ checks `IsPuzzleMode`,
/// then `IsChallengeMode` (the complement of the other three), then
/// `IsSurvivalMode`; checking survival before the complement gives the same
/// split.
pub fn restart_prompt_keys(mode: GameMode) -> (&'static str, &'static str) {
    let value = mode as i32;
    // ref: LawnApp::IsPuzzleMode (1985-1990)
    let puzzle = (GameMode::GamemodeScaryPotter1 as i32
        ..=GameMode::GamemodeScaryPotterEndless as i32)
        .contains(&value)
        || (GameMode::GamemodePuzzleIZombie1 as i32
            ..=GameMode::GamemodePuzzleIZombieEndless as i32)
            .contains(&value);
    // ref: LawnApp::IsSurvivalMode (1980-1983)
    let survival = (GameMode::GamemodeSurvivalNormalStage1 as i32
        ..=GameMode::GamemodeSurvivalEndlessStage5 as i32)
        .contains(&value);
    if puzzle {
        ("[RESTART_PUZZLE_HEADER]", "[RESTART_PUZZLE_BODY]")
    } else if survival {
        ("[RESTART_SURVIVAL_HEADER]", "[RESTART_SURVIVAL_BODY]")
    } else if mode != GameMode::GamemodeAdventure {
        // ref: LawnApp::IsChallengeMode (1992-1995)
        ("[RESTART_CHALLENGE_HEADER]", "[RESTART_CHALLENGE_BODY]")
    } else {
        ("[RESTART_LEVEL_HEADER]", "[RESTART_LEVEL_BODY]")
    }
}

/// The "[MODE_LOCKED]" body a dimmed door answers with, if any.
/// // ref: GameSelector.cpp:1181-1195
pub fn locked_mode_body(
    selector: &SelectorState,
    button: pvz_ui::selector::SelectorButton,
) -> Option<&'static str> {
    use pvz_ui::selector::SelectorButton;
    if !selector.click_is_blocked(button) {
        return None;
    }
    match button {
        SelectorButton::Minigame => Some(pvz_ui::selector::MINIGAME_LOCKED_BODY),
        SelectorButton::Puzzle => Some(pvz_ui::selector::PUZZLE_LOCKED_BODY),
        SelectorButton::Survival => Some(pvz_ui::selector::SURVIVAL_LOCKED_BODY),
        _ => None,
    }
}

/// ref: GameSelector::ClickedAdventure (1146-1173) -- a mode door was
/// pressed: stop the music, disable every door and start the 450-tick
/// starting-game countdown. The zombie hand itself is spawned by the shell
/// (the AssetStore owns it); this only arms the countdown the update loop
/// runs, and the board does not build until route_starting_game fires.
pub fn start_selector_countdown(session: &mut AppSession, events: &mut Vec<SceneEvent>) {
    // ref: 1146 -- StopAllMusic, then a lose-music sample
    session.starting_game = true;
    events.push(SceneEvent::MusicChange("STOP_MUSIC"));
    events.push(SceneEvent::Sound("SOUND_LOSEMUSIC"));
    // ref: 1147-1173 -- every door is disabled (the draw path reads
    // starting_game to stop answering the hover) and the hand is raised.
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

/// ref: GameSelector::Update (761-793) -- the starting-game countdown finished
/// (450 ticks) and the selector is killed; route which mode the board builds.
///
/// The C++ checks the ice demo, the first-time intro, the magic-taco store and
/// the zen tutorial in order, falling through to a normal adventure. The port
/// only reaches the adventure and zen-tutorial branches today (ice demo is
/// hard-coded off and the store intro is M6), but the ordering is kept.
pub fn route_starting_game(session: &mut AppSession, events: &mut Vec<SceneEvent>) {
    // ref: 763 -- KillGameSelector (the selector is gone; the scene changes)
    // ref: 764-767 -- IsIceDemo -> GAMEMODE_CHALLENGE_ICE (unreachable in port)
    // ref: Board::InitLevel (1336) -- an adventure board's level is the player
    // profile's level (`mLevel = mPlayerInfo->mLevel`), and the selector's own
    // `mLevel` is that same value. Syncing it here *before* the intro gate keeps
    // a level-6 profile from looking like a level-1 first playthrough after a
    // restart (the boot default is 1).
    if let Some(level) = session.player.as_ref().map(|p| p.level) {
        session.level = level;
    }
    // ref: 768-772 -- first-time adventure + level 1 + **no save file** -> INTRO.
    // C++ (GameSelector.cpp:771) gates on `!mApp->SaveFileExists()`, not on the
    // profile being absent: with a mid-level save the intro is skipped and
    // PreNewGame(ADVENTURE, true) below resumes it.
    //
    // GAMEMODE_INTRO is the opening cinematic (`CutScene::UpdateIntro`,
    // CutScene.cpp:2232-2263): its board is the pool lawn (Board.cpp:941)
    // planted with a full garden and a horde, it pans across it, and at
    // `TimeIntro_End` it starts the real adventure. The film is driven by
    // `tick_intro`, which then rebuilds the level as GAMEMODE_ADVENTURE.
    let first_time = session
        .player
        .as_ref()
        .map(|p| p.finished_adventure == 0)
        .unwrap_or(true);
    if first_time && session.level == 1 && !session.has_saved_game() {
        session.game_mode = pvz_core::enums::GameMode::GamemodeIntro;
        session.pre_new_game();
        return;
    }
    // ref: 773-780 -- mNeedsMagicTacoReward + level 35 -> store intro then
    // adventure
    if session
        .player
        .as_ref()
        .map(|p| p.needs_magic_taco_reward != 0)
        .unwrap_or(false)
        && session.level == 35
    {
        session.open_award_store(601);
        return;
    }
    // ref: 781-787 -- the zen tutorial (already gated at click time)
    if pvz_ui::selector::SelectorState::should_do_zen_tutorial_before_adventure(
        session.player.as_ref(),
        &AppFacts {
            is_ice_demo: false,
            is_trial_stage_locked: session.trial_locked,
            has_finished_adventure: !first_time,
            unlock_selector_cheat: session.cheat_keys,
        },
    ) {
        session.game_mode = pvz_core::enums::GameMode::GamemodeChallengeZenGarden;
        session.pre_new_game();
        session.setup_for_zen_tutorial(events);
        return;
    }
    // ref: 788-793 -- otherwise a normal adventure.
    //
    // The C++ passes `theLookForSavedGame = true` here, and
    // `PreNewGame` asks `TryLoadGame`: a mid-level save of *this* profile is
    // resumed. `pre_new_game_with(true)` does exactly that, and everything
    // below builds the level fresh when there is nothing to resume. The port
    // used to call `load_saved_game()` here *and* build a board
    // unconditionally afterwards, so a stale `.v4` of a previous session was
    // painted first and then overwritten by the fresh level -- the board
    // visibly jumped from the old level to the new one on the very first
    // frame of the intro.
    session.game_mode = pvz_ui::selector::SelectorState::adventure_mode();
    session.pre_new_game_with(true);
    let _ = events;
}

// =====================================================================
// The chooser context: reads the board / player / cutscene the way the
// C++ chooser touches mApp-> / mBoard->
// =====================================================================

/// The chooser's shell responses: sounds go to the log, dialogs are declined,
/// the store/almanac switches the scene.
/// // ref: the mApp-> calls in SeedChooserScreen.cpp
/// Pending shell actions the caller routes after the call (the shell cannot
/// hold the session while the chooser context borrows it).
pub struct ChooserShell {
    pub open_scene: Option<Scene>,
}

impl pvz_ui::seed_chooser::ChooserResponses for ChooserShell {
    fn repick_warning(&mut self, _message: &str) -> bool {
        // ref: LawnMessageBox(DIALOG_CHOOSER_WARNING) == ID_YES: auto-yes keeps
        // the deterministic flow until a dialog batch exists
        true
    }

    fn full_version_prompt(&mut self) -> bool {
        // ref: the "[GET_FULL_VERSION_*]" prompt -> back to the main menu
        self.open_scene = Some(Scene::Selector);
        false
    }

    fn play_sound(&mut self, sound: pvz_ui::seed_chooser::ChooserSound) {
        tracing::debug!(?sound, "chooser sound");
    }

    fn set_cursor(&mut self, _hand: bool) {}

    fn open_imitater_dialog(&mut self) {
        // ref: 1010-1020 -- the dialog opens over the chooser
        self.open_scene = Some(Scene::Overlay(OverlayKind::Imitater));
    }

    fn open_almanac(&mut self) {
        self.open_scene = Some(Scene::Overlay(OverlayKind::Almanac {
            seed: pvz_core::enums::SeedType::SeedNone,
            zombie: -1,
        }));
    }

    fn open_store(&mut self) -> bool {
        self.open_scene = Some(Scene::Overlay(OverlayKind::Store));
        false
    }

    fn open_options(&mut self) {
        self.open_scene = Some(Scene::Overlay(OverlayKind::Options));
    }

    fn show_click_to_continue(&mut self) {}

    fn clear_click_to_continue(&mut self) {}
}

// =====================================================================
// Crazy Dave's pre-level dialog
// =====================================================================

/// The string-table half of Dave's dialog.
///
/// The core's `advance_crazy_dave_dialog` looks lines up
/// (`AdvanceCrazyDaveText` -> `PvzpStringListExists`) and the session holds no
/// assets, so the shell hands the table in through this adapter -- the same
/// split `ChooserShell`/`StoreShell` use for the screens.
pub struct DaveShell<'a> {
    pub session: &'a mut AppSession,
    pub strings: &'a pvz_asset::StringTable,
}

impl DaveShell<'_> {
    /// ref: LawnApp::GetCrazyDaveText (2371-2379) -- the line with its three
    /// substitutions. The port translates the key first, which is what the
    /// original game does; the C++ substitutes into the raw key and lets the
    /// draw path translate it, so its substitutions never land.
    fn text(&self, index: i32) -> String {
        self.session.dave_message_text(index, self.strings)
    }
}

impl pvz_core::cutscene::CutsceneDave for DaveShell<'_> {
    fn crazy_dave_message_index(&self) -> i32 {
        self.session.crazy_dave.message_index
    }

    fn set_crazy_dave_message_index(&mut self, index: i32) {
        self.session.crazy_dave.message_index = index;
        // keep the cut scene's mirror in step: its time-stop check reads it
        if let Some(cutscene) = self.session.cutscene.as_mut() {
            cutscene.crazy_dave_message_index = index;
        }
    }

    /// ref: LawnApp::AdvanceCrazyDaveText (2359-2369)
    fn advance_crazy_dave_text(&mut self) -> bool {
        let next = self.session.crazy_dave.message_index + 1;
        let key = format!("[CRAZY_DAVE_{next}]");
        if !self.strings.contains_key(&key) {
            return false;
        }
        let text = self.text(next);
        self.session.crazy_dave.talk_index(next, &text);
        self.set_crazy_dave_message_index(next);
        true
    }

    fn crazy_dave_leave(&mut self) {
        self.session.crazy_dave.leave();
        self.set_crazy_dave_message_index(-1);
    }

    fn crazy_dave_talk(&mut self, index: i32) {
        let text = self.text(index);
        self.session.crazy_dave.talk_index(index, &text);
        self.set_crazy_dave_message_index(index);
    }

    fn coins(&self) -> i32 {
        self.session.player.as_ref().map(|p| p.coins).unwrap_or(0)
    }

    fn add_coins(&mut self, amount: i32) {
        if let Some(player) = self.session.player.as_mut() {
            player.coins = (player.coins + amount).max(0);
        }
    }

    fn packet_upgrades(&self) -> u32 {
        self.session.packet_upgrades().max(0) as u32
    }

    fn set_packet_upgrades(&mut self, value: u32) {
        if let Some(player) = self.session.player.as_mut() {
            let index = pvz_core::enums::StoreItem::StoreItemPacketUpgrade as usize;
            if index < player.purchases.len() {
                player.purchases[index] = value;
            }
        }
    }

    fn didnt_purchase_packet_upgrade(&self) -> i32 {
        self.session
            .player
            .as_ref()
            .map(|p| p.didnt_purchase_packet_upgrade)
            .unwrap_or(0)
    }

    fn set_didnt_purchase_packet_upgrade(&mut self, value: i32) {
        if let Some(player) = self.session.player.as_mut() {
            player.didnt_purchase_packet_upgrade = value;
        }
    }

    fn tree_food_owned(&self) -> bool {
        // ref: a tree food purchase is the count offset plus how many were
        // eaten, so "owned" means the offset bit is set
        let offset = pvz_core::save::player::PURCHASE_COUNT_OFFSET;
        self.session
            .player
            .as_ref()
            .map(|p| p.purchases[pvz_core::enums::StoreItem::StoreItemTreeFood as usize] >= offset)
            .unwrap_or(false)
    }

    fn set_tree_food_owned(&mut self) {
        let offset = pvz_core::save::player::PURCHASE_COUNT_OFFSET;
        if let Some(player) = self.session.player.as_mut() {
            let index = pvz_core::enums::StoreItem::StoreItemTreeFood as usize;
            if index < player.purchases.len() {
                player.purchases[index] = offset;
            }
        }
    }

    /// ref: 1620 -- `mBoard->mSeedBank->UpdateWidth()` after the upsell
    fn seed_bank_update_width(&mut self) {
        self.session.update_seed_bank_width();
    }

    fn write_user_config(&mut self) {
        self.session.pending_user_write = true;
    }

    /// ref: 1614 -- the extra-slot upsell. The port has no `LawnMessageBox` on
    /// this path yet, so the offer is declined (which is what the original
    /// does when the player says no) rather than silently bought.
    fn purchase_slot_prompt(&mut self, _slots: i32, _cost: i32) -> bool {
        false
    }

    /// ref: Challenge::ShovelAddWallnuts -- only the shovel and squirrel
    /// challenges grow wall-nuts, and neither is reachable yet
    fn shovel_add_wallnuts(&mut self) {}

    /// ref: 1600-1601 -- the bowling stripe for the repeat visit
    fn set_show_bowling_line(&mut self, value: bool) {
        if let Some(board) = self.session.board.as_mut() {
            board.challenge.show_bowling_line = value;
        }
    }

    fn enable_grave_stones(&mut self) {
        if let Some(board) = self.session.board.as_mut() {
            // ref: CutScene.cpp:1647-1648 -- mEnableGraveStones = true AND
            // AddGraveStoneParticles() (every stone puffs its dirt + foley)
            board.base.enable_gravestones = true;
            board.add_all_grave_stone_particles();
        }
    }

    /// ref: 1546 -- "pick up the shovel" starts the tutorial
    fn start_shovel_tutorial(&mut self) {
        let shovel = self.session.shovel_button;
        let effects = {
            let Some(board) = self.session.board.as_mut() else {
                return;
            };
            pvz_core::gameplay::set_tutorial_state(
                board,
                pvz_core::enums::TutorialState::TutorialShovelPickup,
                shovel,
            )
        };
        self.session.apply_tutorial_effects(&effects);
    }

    fn music_choose_seeds(&mut self) {
        self.session.pending_music = Some("CHOOSE_YOUR_SEEDS");
    }
    fn music_zen_garden(&mut self) {
        self.session.pending_music = Some("ZEN_GARDEN");
    }
    fn music_fade_out(&mut self) {
        self.session.pending_music = Some("STOP_MUSIC");
    }
    fn play_bungee_scream(&mut self) {
        self.session.pending_sounds.push("SOUND_BUNGEE_SCREAM");
    }

    fn is_final_boss_adventure(&self) -> bool {
        self.session
            .board
            .as_ref()
            .map(|b| b.is_final_boss_level() && b.is_adventure_mode())
            .unwrap_or(false)
    }

    fn is_tree_of_wisdom(&self) -> bool {
        self.session.game_mode == GameMode::GamemodeTreeOfWisdom
    }

    fn choose_seeds_on_current_level(&self) -> bool {
        let finished = self.session.has_finished_adventure();
        self.session
            .board
            .as_ref()
            .map(|b| b.choose_seeds_on_current_level(finished))
            .unwrap_or(false)
    }

    fn non_scrolling(&self) -> bool {
        self.session
            .board
            .as_ref()
            .map(pvz_core::cutscene::is_non_scrolling_cutscene)
            .unwrap_or(false)
    }
}

impl AppSession {
    /// ref: LawnApp::GetCrazyDaveText (2371-2379) -- the localized line with
    /// the three substitutions, both money values formatted by GetMoneyString.
    pub fn dave_message_text(&self, index: i32, strings: &pvz_asset::StringTable) -> String {
        let player_name = self
            .player
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let money = self.player.as_ref().map(|p| p.coins).unwrap_or(0);
        let cost =
            pvz_core::cutscene::packet_upgrade_cost(self.packet_upgrades().max(0) as u32);
        let translate = |key: &str, default: &str| {
            if strings.contains_key(key) {
                strings.translate(key)
            } else {
                default.to_string()
            }
        };
        pvz_ui::crazy_dave::crazy_dave_text(
            index,
            &player_name,
            &pvz_ui::board_hud::get_money_string(money),
            &pvz_ui::board_hud::get_money_string(cost),
            &translate,
        )
    }

    /// ref: LawnApp::CrazyDaveTalkIndex (2512-2517)
    pub fn talk_dave_index(&mut self, index: i32, strings: &pvz_asset::StringTable) {
        let text = self.dave_message_text(index, strings);
        self.crazy_dave.talk_index(index, &text);
        self.crazy_dave.message_index = index;
    }

    /// ref: LawnApp::AdvanceCrazyDaveText (2359-2369) -- step to the next
    /// numbered line when it exists; returns false at the end of the script.
    pub fn advance_dave_text_index(&mut self, strings: &pvz_asset::StringTable) -> bool {
        let next = self.crazy_dave.message_index + 1;
        let key = format!("[CRAZY_DAVE_{next}]");
        if !strings.contains_key(&key) {
            return false;
        }
        let text = self.dave_message_text(next, strings);
        self.crazy_dave.talk_index(next, &text);
        self.crazy_dave.message_index = next;
        true
    }

    /// ref: mBoard->mSeedBank->UpdateWidth() (StoreScreen.cpp:977-980)
    pub fn update_seed_bank_width(&mut self) {
        let seeds = self.seeds_available();
        let upgrades = self.packet_upgrades();
        let Some(board) = self.board.as_mut() else {
            return;
        };
        let packets = board.num_seeds_in_bank(upgrades, seeds);
        // C++ reads mPurchases[STORE_ITEM_PACKET_UPGRADE] live on every loot
        // roll; the port caches that value on the board, so refresh it with
        // the slot count the player just bought.
        board.packet_upgrades = upgrades;
        board.seed_bank.update_width(packets);
        let conveyor = board.has_conveyor_belt_seed_bank();
        for (index, packet) in board
            .seed_packets
            .iter_mut()
            .enumerate()
            .take(packets.max(0) as usize)
        {
            packet.x = pvz_core::seed_bank::SeedBank::packet_position_x(
                index as i32,
                packets,
                false,
                conveyor,
            );
        }
    }

    /// ref: StoreScreen.cpp:1056-1059 -- an open seed chooser re-lays its
    /// bank cards out after a purchase (the extra-slot upgrade changes the
    /// spacing table, so the banked cards must move with it).
    pub fn update_chooser_after_purchase(&mut self) {
        if self.chooser.is_none() {
            return;
        }
        let (chooser, rest) = self.split_chooser();
        chooser.update_after_purchase(rest as &mut dyn ChooserContext);
    }

    /// ref: LawnApp::CrazyDaveEnter (2452-2472) -- the store is never a stormy
    /// level intro, so the grey colour override stays off.
    pub fn crazy_dave_enter(&mut self) {
        let span = pvz_ui::crazy_dave::ENTER_BLINK_MAX - pvz_ui::crazy_dave::ENTER_BLINK_MIN + 1;
        let roll = self.app_rng.next_bounded(span as u32) as i32;
        let mut rand = |min: i32, max: i32| min + roll % (max - min + 1).max(1);
        self.crazy_dave.enter(false, &mut rand);
        self.crazy_dave.message_index = -1;
        self.crazy_dave.message_text.clear();
    }

    /// ref: LawnApp::CrazyDaveTalkIndex (2512-2517) -- start a numbered line.
    pub fn start_dave_dialog(&mut self, index: i32, strings: &pvz_asset::StringTable) {
        let mut shell = DaveShell {
            session: self,
            strings,
        };
        pvz_core::cutscene::CutsceneDave::crazy_dave_talk(&mut shell, index);
    }

    /// ref: CutScene::MouseDown (1652-1669) -> AdvanceCrazyDaveDialog -- one
    /// click, one line. When the last line has been read Dave leaves and, for
    /// the shovel tutorial, the TUTORIAL_SHOVEL_PICKUP state goes up instead
    /// (Core's advance_crazy_dave_dialog handles that through the trait).
    pub fn advance_dave_dialog(&mut self, strings: &pvz_asset::StringTable) {
        let mut events = Vec::new();
        let mut shell = DaveShell {
            session: self,
            strings,
        };
        pvz_core::cutscene::advance_crazy_dave_dialog(&mut shell, false, &mut events);
    }

    /// ref: Board::IsScaryPotterDaveTalking (Board.cpp:7368-7371)
    pub fn scary_potter_dave_talking(&self) -> bool {
        self.crazy_dave.state != pvz_core::enums::CrazyDaveState::CrazyDaveOff
            && self.board.as_ref().is_some_and(|board| {
                board.is_scary_potter_level() && board.base.next_survival_stage_counter > 0
            })
    }

    /// ref: Challenge::AdvanceCrazyDaveDialog (993-1011) -- one click or key
    /// while the vase-breaker's mid-level Dave is on screen. Past line 2702 /
    /// 2801 the next stage's pots appear (and the rake is placed).
    pub fn advance_scary_potter_dave(&mut self, strings: &pvz_asset::StringTable) {
        if !self.scary_potter_dave_talking() || self.crazy_dave.message_index == -1 {
            return;
        }
        if !self.advance_dave_text_index(strings) {
            self.crazy_dave.leave();
            self.crazy_dave.message_index = -1;
            if let Some(cutscene) = self.cutscene.as_mut() {
                cutscene.crazy_dave_message_index = -1;
            }
            return;
        }
        let message = self.crazy_dave.message_index;
        if message == 2702 || message == 2801 {
            if let Some(board) = self.board.as_mut() {
                pvz_core::challenge::scary_potter_populate_board(board);
                board.pending_sounds.push("FOLEY_PLANT");
            }
            // ref: Challenge::AdvanceCrazyDaveDialog (1006-1010) -- the next
            // stage's rake, bought from the store
            let rake_slot = pvz_core::enums::StoreItem::StoreItemRake as usize;
            let mut rake_purchase = self
                .player
                .as_ref()
                .map(|p| p.purchases[rake_slot])
                .unwrap_or(0);
            if let Some(board) = self.board.as_mut() {
                pvz_core::cutscene::place_rake(board, &mut rake_purchase);
            }
            if let Some(player) = self.player.as_mut() {
                player.purchases[rake_slot] = rake_purchase;
            }
        }
    }

    /// One board click, shovel included: hit test, apply, report.
    ///
    /// // ref: Board::MouseDown (4363-4460) -- the shovel plate (4128-4140),
    /// a tool in hand (3982-4024), then the coins, packets and planting.
    /// The shell plays the foley the outcome asks for.
    pub fn board_click(&mut self, x: i32, y: i32) -> pvz_core::gameplay::ClickOutcome {
        let shovel = self.shovel_button;
        let (outcome, effects) = {
            let Some(board) = self.board.as_mut() else {
                return pvz_core::gameplay::ClickOutcome::Nothing;
            };
            pvz_core::gameplay::board_mouse_down_with_tool(board, x, y, shovel)
        };
        self.apply_tutorial_effects(&effects);
        // ref: Challenge::ScaryPotterMalletPot (3802-3813) -- AddReanimation at
        // the pot's pixel square, REANIM_HAMMER playing anim_pot_open at 40 fps.
        if outcome == pvz_core::gameplay::ClickOutcome::MalletPot {
            if let Some(board) = self.board.as_ref() {
                if let Some(path) = pvz_core::reanim_defs::reanim_file(
                    pvz_core::reanim_defs::ReanimationType::ReanimHammer,
                ) {
                    let grid_x = board.challenge.challenge_grid_x;
                    let grid_y = board.challenge.challenge_grid_y;
                    self.challenge_mallet = Some(CutsceneReanim {
                        path,
                        x: board.grid_to_pixel_x(grid_x) as f32 + board.offset_x as f32,
                        y: board.grid_to_pixel_y(grid_x, grid_y) as f32 + board.offset_y as f32,
                        age: 0,
                        scale_x: 1.0,
                        scale_y: 1.0,
                        anim_time: 0.0,
                        anim_rate: 40.0,
                        loop_once_and_hold: true,
                        play_once: false,
                        layer: Some("anim_pot_open"),
                        track_color: None,
                        shake_track: None,
                        shake_override: 0.0,
                    });
                }
            }
        }
        outcome
    }

    /// Who owns a click during the level intro.
    /// // ref: CutScene::MouseDown (1652-1669) + AdvanceCrazyDaveDialog's
    /// `mCrazyDaveMessageIndex == -1` guard (1538-1543)
    ///
    /// Dave's box takes the click only while a line is actually up. The port
    /// used to treat the whole Dave window as a dialog click, which swallowed
    /// every tutorial click: on adventure 1-5 the intro sits at cut scene time
    /// 2760 (well inside `TimePanRightEnd + mCrazyDaveTime`) with no line
    /// pending, so the shovel plate could never be picked up.
    pub fn intro_click_target(&self) -> IntroClick {
        if self.crazy_dave.message_index != -1 {
            return IntroClick::DaveDialog;
        }
        let in_shovel = self
            .board
            .as_ref()
            .map(|board| {
                pvz_core::cutscene::Cutscene::is_in_shovel_tutorial(board.base.tutorial_state)
            })
            .unwrap_or(false);
        if in_shovel {
            IntroClick::Board
        } else {
            IntroClick::None
        }
    }

    /// One click during the level intro.
    /// // ref: Board::MouseDown (4401-4404) -> CutScene::MouseDown (1652-1669)
    ///
    /// Returns the board outcome when the click reached the board.
    pub fn level_intro_click(
        &mut self,
        x: i32,
        y: i32,
        strings: &pvz_asset::StringTable,
    ) -> Option<pvz_core::gameplay::ClickOutcome> {
        // ref: CutScene::MouseDown (1652-1669) -- the upsell ignores the cheat
        // click; a showing Dave advances; otherwise cheat keys cancel. The
        // board half (Board::MouseDown 4401-4404 still runs after the cut
        // scene call) is the shovel tutorial click.
        let target = self.intro_click_target();
        if !(self.cheat_keys && self.game_mode == GameMode::GamemodeUpsell) {
            let showing_dave = self
                .cutscene
                .as_ref()
                .is_some_and(|cutscene| cutscene.is_showing_crazy_dave());
            if showing_dave || target == IntroClick::DaveDialog {
                self.advance_dave_dialog(strings);
            } else if self.cheat_keys {
                self.cancel_intro(Some(strings));
            }
        }
        if target == IntroClick::Board {
            Some(self.board_click(x, y))
        } else {
            None
        }
    }

    /// A right click over the board.
    /// // ref: Board::MouseDownWithPlant (3587-3592) + MouseDownWithTool
    /// (3984-3988) -- the seed goes back to its packet, the tool leaves the
    /// hand.
    pub fn cancel_cursor(&mut self) -> pvz_core::gameplay::ClickOutcome {
        if self.zen_active() {
            // ref: Board::MouseDownWithTool 3984-3989 -- the right button puts
            // the held zen tool down and drops the glove's plant back
            if let Some(board) = self.board.as_mut() {
                board.zen.cursor_tool = pvz_core::zen_garden::ZenTool::Normal;
                board.zen.glove_plant = None;
                board.zen.highlighted_plant = None;
                board.pending_sounds.push("FOLEY_DROP");
            }
            return pvz_core::gameplay::ClickOutcome::Nothing;
        }
        let shovel = self.shovel_button;
        let (outcome, effects) = {
            let Some(board) = self.board.as_mut() else {
                return pvz_core::gameplay::ClickOutcome::Nothing;
            };
            pvz_core::gameplay::cancel_cursor_with_effects(board, shovel)
        };
        self.apply_tutorial_effects(&effects);
        outcome
    }

    /// Turn the tutorial writes into session state: the advice line, the
    /// flashing arrow and the cut-scene rewind.
    ///
    /// // ref: Board::SetTutorialState (5570-5629)
    pub fn apply_tutorial_effects(&mut self, effects: &[pvz_core::gameplay::TutorialEffect]) {
        for effect in effects {
            match effect {
                pvz_core::gameplay::TutorialEffect::Advice { label, style } => {
                    self.message.set(label, *style);
                }
                pvz_core::gameplay::TutorialEffect::ClearAdvice => self.message.clear(),
                pvz_core::gameplay::TutorialEffect::ShowArrow { x, y } => {
                    // ref: TutorialArrowShow (3969-3974) -- a
                    // PARTICLE_SEED_PACKET_PICK on the top render layer, and
                    // `mTutorialParticleID` remembers it
                    let order = pvz_core::board::Board::make_render_order(
                        pvz_core::enums::RenderLayer::RenderLayerTop,
                        0,
                        0,
                    );
                    self.tutorial_arrow = self.spawn_particle(
                        pvz_core::enums::ParticleEffect::ParticleSeedPacketPick,
                        *x as f32,
                        *y as f32,
                        order,
                    );
                }
                // ref: TutorialArrowRemove (3976-3980) -- kill the system the
                // arrow handle points at
                pvz_core::gameplay::TutorialEffect::RemoveArrow => {
                    if let Some(id) = self.tutorial_arrow.take() {
                        self.particles.die_by_id(id);
                    }
                }
                pvz_core::gameplay::TutorialEffect::RewindCutscene {
                    time,
                    dave_dialog_start,
                } => {
                    if let Some(cutscene) = self.cutscene.as_mut() {
                        cutscene.cutscene_time = *time;
                        cutscene.pending_dave_dialog_start = *dave_dialog_start;
                        cutscene.crazy_dave_message_index = -1;
                    }
                }
            }
        }
    }
}
impl AppSession {
    /// Split the chooser field away from the rest of the session so the chooser
    /// can borrow its context while the shell drives it.
    ///
    /// SAFETY: `chooser` does not overlap `board`/`player`/`cutscene`/scalar
    /// fields — they are separate `Option`/struct members, the pointer keeps
    /// the two mutable borrows in disjoint memory.
    fn split_chooser(&mut self) -> (&mut SeedChooserScreen, &mut AppSession) {
        let chooser = &mut self.chooser as *mut Option<SeedChooserScreen>;
        // SAFETY: the pointer points at a live field; the returned &mut borrows
        // disjoint state for the duration of the call chain below.
        let chooser = unsafe { chooser.as_mut().unwrap().as_mut().unwrap() };
        (chooser, self)
    }

    /// One chooser mouse-down. // ref: SeedChooserScreen::MouseDown
    pub fn chooser_mouse_down(&mut self, x: i32, y: i32) -> pvz_ui::seed_chooser::MouseDownResult {
        let (chooser, rest) = self.split_chooser();
        // ref: GameButton::Update (256) -- mIsDown mirrors the manager's held
        // button, so the plate depresses while the pointer is down
        chooser.mouse_held = true;
        let mut shell = ChooserShell { open_scene: None };
        let result = chooser.mouse_down(rest as &mut dyn ChooserContext, &mut shell, x, y);
        self.apply_chooser_scene(shell.open_scene);
        result
    }

    /// Follow the scene a chooser response asked for, building the Imitater box
    /// the first time it is requested.
    /// // ref: 1010-1020 -- `new ImitaterDialog()` then `AddDialog`
    fn apply_chooser_scene(&mut self, scene: Option<Scene>) {
        let Some(scene) = scene else {
            return;
        };
        // ref: DoAlmanacDialog(SEED_NONE, zombie) -- the chooser opens a fresh
        // almanac, often focused on the zombie under the pointer
        if let Scene::Overlay(OverlayKind::Almanac { seed, zombie }) = scene {
            self.open_almanac_dialog(seed, zombie);
            return;
        }
        if scene == Scene::Overlay(OverlayKind::Imitater) && self.imitater_dialog.is_none() {
            self.imitater_dialog = Some(pvz_ui::imitater_dialog::ImitaterDialog::new());
        }
        // ref: SeedChooserScreen.cpp:738-748 -- the chooser's store arrow
        // opens the store over the picker with a "back to game" plate.
        if scene == Scene::Overlay(OverlayKind::Store) {
            self.store_parent = Some(Scene::SeedChoosing);
            if self.store.is_none() {
                let mut screen = pvz_ui::store::StoreScreen::new(self, pvz_ui::store::StoreIntro::None);
                screen.back_button.label = "STORE_BACK_TO_GAME";
                self.store = Some(screen);
            } else if let Some(screen) = self.store.as_mut() {
                screen.back_button.label = "STORE_BACK_TO_GAME";
            }
            self.scene_age = 0;
        }
        // ref: 750-756 -- the chooser's menu plate opens the options box over
        // the pick screen; remember who raised it so Back To Game returns here
        if scene == Scene::Overlay(OverlayKind::Options) {
            self.options_from_chooser = true;
            // ref: SeedChooserScreen.cpp:755 -> DoNewOptions(false) -> AddDialog
            // -> ModalOpen (LawnApp.cpp:1100-1106) -> Board::Pause(true). The
            // intro branch of Board::Pause (4659-4663) keeps the audio playing.
            self.pause_board_for_menu();
        }
        self.scene = scene;
    }

    /// ref: SeedChooserScreen::Update (517-518) -- the widget copies
    /// `mApp->mWidgetManager->mLastMouseX/Y` every frame; the port hands the
    /// live pointer over instead. Without it the grid never shows its hover
    /// state, its hand cursor or its seed tooltips.
    pub fn chooser_mouse_move(&mut self, x: i32, y: i32) {
        if let Some(chooser) = self.chooser.as_mut() {
            chooser.last_mouse_x = x;
            chooser.last_mouse_y = y;
        }
    }

    /// One chooser mouse-up; `true` when the bank committed (Lets Rock).
    /// // ref: SeedChooserScreen::MouseUp + ButtonDepress
    pub fn chooser_mouse_up(&mut self, x: i32, y: i32) -> bool {
        let (chooser, rest) = self.split_chooser();
        chooser.mouse_held = false;
        let mut shell = ChooserShell { open_scene: None };
        let result = chooser.mouse_up(rest as &mut dyn ChooserContext, &mut shell, x, y);
        self.apply_chooser_scene(shell.open_scene);
        // ref: SeedChooserScreen::ButtonDepress (738-748) -- the store's
        // "go to tree" answer kills the board and starts TREE_OF_WISDOM fresh.
        if let pvz_ui::seed_chooser::ButtonDepressResult::Store {
            go_to_tree_now: true,
        } = result
        {
            self.chooser = None;
            self.board = None;
            self.cutscene = None;
            self.game_mode = GameMode::GamemodeTreeOfWisdom;
            self.level = 1;
            self.pre_new_game_with(false);
            return false;
        }
        if !matches!(result, pvz_ui::seed_chooser::ButtonDepressResult::Start) {
            return false;
        }
        self.commit_chooser_bank();
        true
    }

    /// ref: SeedChooserScreen::CloseSeedChooser (1088-1106) -- write the
    /// player's picks into the bank.
    ///
    /// `close_seed_chooser` returns the slots but the shell owns the packets,
    /// so this is where the picks finally reach `mSeedBank->mSeedPackets`.
    /// Without it the chooser closed, the cutscene ended and the level started
    /// with every packet still `SEED_NONE` -- a bank full of empty card slots.
    fn commit_chooser_bank(&mut self) {
        let slots = {
            let (chooser, rest) = self.split_chooser();
            chooser.close_seed_chooser(rest as &mut dyn ChooserContext)
        };
        // ref: 1122-1125 -- these modes return from SetPacketType before the
        // refresh arms, so their packets start fully charged
        let no_start_refresh = match self.game_mode {
            GameMode::GamemodeChallengeBeghouled
            | GameMode::GamemodeChallengeBeghouledTwist
            | GameMode::GamemodeChallengeZombiquarium
            | GameMode::GamemodeChallengeLastStand
            | GameMode::GamemodeChallengeWhackAZombie => true,
            mode => {
                (GameMode::GamemodePuzzleIZombie1 as i32
                    ..=GameMode::GamemodePuzzleIZombieEndless as i32)
                    .contains(&(mode as i32))
                    || (GameMode::GamemodeScaryPotter1 as i32
                        ..=GameMode::GamemodeScaryPotterEndless as i32)
                        .contains(&(mode as i32))
            }
        };
        let Some(board) = self.board.as_mut() else {
            return;
        };
        for slot in slots {
            if slot.index < 0 || slot.index >= pvz_core::constants::SEEDBANK_MAX {
                continue;
            }
            // ref: 1096-1103 -- SetPacketType, then the chosenseed's refresh
            // carry-over for the survival repick (a packet that was recharging
            // stays recharging).
            //
            // The two SetPacketType flags are the C++'s app reads (1122-1138):
            // the modes that never start a packet on cooldown, and survival
            // past its first stage. Neither list has a chooser except the
            // survival repick, and the challenge stage is not modelled yet, so
            // the stage flag stays false.
            let packet = &mut board.seed_packets[slot.index as usize];
            let refresh =
                packet.set_packet_type(slot.seed_type, slot.imitater_type, false, no_start_refresh);
            if slot.refreshing {
                packet.refresh_counter = slot.refresh_counter;
                packet.refresh_time = refresh.refresh_time;
                packet.refreshing = true;
                packet.active = false;
            }
        }
    }
}
impl ChooserContext for AppSession {
    fn has_seed_type(&self, seed: pvz_core::enums::SeedType) -> bool {
        // ref: LawnApp::HasSeedType (LawnApp.cpp:2266-2299)
        self.seed_is_unlocked(seed)
    }

    fn seeds_available(&self) -> i32 {
        pvz_core::board::Board::seeds_available(self.level(), self.has_finished_adventure())
    }

    fn num_packets(&self) -> i32 {
        // ref: mBoard->mSeedBank->mNumPackets -- InitLevel / UpdateWidth write
        // the live count (6 + packet upgrades, capped by the modes). Reading
        // the compact purchases index 6 treated the Spikerock purchase as an
        // upgrade and pinned the chooser bank at 6.
        self.board
            .as_ref()
            .map(|b| b.seed_bank.num_packets)
            .unwrap_or(6)
    }

    fn packet_position_x(&self, index: i32) -> i32 {
        pvz_core::seed_bank::SeedBank::packet_position_x(
            index,
            self.num_packets(),
            false,
            self.board
                .as_ref()
                .map(|b| b.has_conveyor_belt_seed_bank())
                .unwrap_or(false),
        )
    }

    /// ref: GetSeedPositionInBank (308-312) -- the chooser places its bank
    /// cards with the *live* `mSeedBank->mX/mY`, so the strip's slide-in and
    /// its 0 -> 10 slide right both move the cards with the plate. Reading the
    /// rest position (10, 0) instead put every banked card 10 px right of its
    /// slot, and a strip still sliding in had its cards fly in from nowhere.
    fn bank_origin(&self) -> (i32, i32) {
        self.board
            .as_ref()
            .map(|board| (board.seed_bank.x, board.seed_bank.y))
            .unwrap_or_else(pvz_core::seed_bank::SeedBank::rest_position)
    }

    fn screen_origin(&self) -> (i32, i32) {
        (0, self.chooser.as_ref().map(|c| c.y).unwrap_or(0))
    }

    fn seed_not_recommended_for_level(&self, seed: pvz_core::enums::SeedType) -> u32 {
        self.board
            .as_ref()
            .map(|b| b.seed_not_recommended_for_level(seed))
            .unwrap_or(0)
    }

    fn zombie_allowed(&self, zombie: pvz_core::enums::ZombieType) -> bool {
        self.board
            .as_ref()
            .map(|b| b.zombie_allowed(zombie))
            .unwrap_or(false)
    }

    fn stage_has_fog(&self) -> bool {
        self.board
            .as_ref()
            .map(|b| b.stage_has_fog())
            .unwrap_or(false)
    }

    fn stage_has_roof(&self) -> bool {
        self.board
            .as_ref()
            .map(|b| b.stage.has_roof())
            .unwrap_or(false)
    }

    fn stage_has_pool(&self) -> bool {
        self.board
            .as_ref()
            .map(|b| b.stage.has_pool())
            .unwrap_or(false)
    }

    fn level(&self) -> i32 {
        self.board.as_ref().map(|b| b.base.level).unwrap_or(1)
    }

    fn level_rand_seed(&self) -> i32 {
        // ref: Board::GetLevelRandSeed (Board.cpp:770-782) -- level + mode seed
        let level = self.level();
        level * 32 + self.game_mode as i32
    }

    fn num_waves(&self) -> i32 {
        self.board.as_ref().map(|b| b.base.num_waves).unwrap_or(0)
    }

    fn zombie_in_wave(&self, wave: i32, index: i32) -> Option<pvz_core::enums::ZombieType> {
        // board.zombie_in_wave returns the raw u32 (0 encodes invalid)
        self.board.as_ref().and_then(|b| {
            let raw = b.zombie_in_wave(wave, index);
            if raw == 0 || raw == u32::MAX {
                None
            } else {
                pvz_core::enums::ZombieType::try_from(raw as i32).ok()
            }
        })
    }

    fn fly_protection_planted(&self) -> bool {
        // ref: FlyProtectionCurrentlyPlanted (SeedChooserScreen.cpp:584-596);
        // no live plant entities in the save-layer board yet, so false
        false
    }

    fn is_survival_repick(&self) -> bool {
        // ref: CutScene::IsSurvivalRepick (Cutscene.cpp:623-625)
        pvz_core::cutscene::is_survival_repick(self.is_survival_mode(), 0, false)
    }

    fn is_seed_choosing(&self) -> bool {
        self.cutscene
            .as_ref()
            .map(|c| c.seed_choosing)
            .unwrap_or(false)
    }

    fn purchase(&self, item: usize) -> u32 {
        self.player
            .as_ref()
            .map(|p| p.purchases.get(item).copied().unwrap_or(0))
            .unwrap_or(0)
    }

    fn has_finished_adventure(&self) -> bool {
        self.player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false)
    }

    fn is_first_time_adventure_mode(&self) -> bool {
        !self.has_finished_adventure()
    }

    fn can_show_almanac(&self) -> bool {
        true
    }

    fn can_show_store(&self) -> bool {
        true
    }

    fn cheat_keys(&self) -> bool {
        self.cheat_keys
    }

    fn app_width(&self) -> i32 {
        800
    }

    fn packet_info(&self, _index: i32) -> Option<(pvz_core::enums::SeedType, bool, i32)> {
        None
    }

    fn rand_below(&mut self, _bound: i32) -> i32 {
        // the app RNG rides the replay stream; the board rng lands in M3's
        // entity batch, 0 keeps the chooser deterministic until then
        0
    }

    fn game_mode(&self) -> pvz_core::enums::GameMode {
        self.game_mode
    }

    fn is_adventure_mode(&self) -> bool {
        self.game_mode == pvz_core::enums::GameMode::GamemodeAdventure
    }

    fn is_trial_stage_locked(&self) -> bool {
        self.trial_locked
    }

    fn is_survival_mode(&self) -> bool {
        self.board
            .as_ref()
            .map(|b| b.is_survival_mode())
            .unwrap_or(false)
    }

    fn choose_seeds_on_current_level(&self) -> bool {
        self.board
            .as_ref()
            .map(|b| b.choose_seeds_on_current_level(self.has_finished_adventure()))
            .unwrap_or(false)
    }

    fn is_before_preloading(&self) -> bool {
        self.cutscene
            .as_ref()
            .map(|c| c.is_before_preloading())
            .unwrap_or(false)
    }
}

// =====================================================================
// The store context: reads the session the way StoreScreen touches
// mApp-> / mPlayerInfo->
// =====================================================================

// =====================================================================
// The almanac context: the reads AlmanacDialog makes of mApp-> / mPlayerInfo->
// =====================================================================

impl pvz_ui::almanac::AlmanacContext for AppSession {
    fn has_seed_type(&self, seed: pvz_core::enums::SeedType) -> bool {
        pvz_ui::seed_chooser::ChooserContext::has_seed_type(self, seed)
    }

    fn player_level(&self) -> i32 {
        self.player.as_ref().map(|p| p.level).unwrap_or(0)
    }

    fn finished_adventure_count(&self) -> u32 {
        self.player
            .as_ref()
            .map(|p| p.finished_adventure)
            .unwrap_or(0)
    }

    fn has_finished_adventure(&self) -> bool {
        self.finished_adventure_count() > 0
    }

    fn is_trial_stage_locked(&self) -> bool {
        self.trial_locked
    }

    /// ref: LawnApp::CanSpawnYetis (LawnApp.cpp:2414-2418)
    fn can_spawn_yetis(&self) -> bool {
        let Some(player) = self.player.as_ref() else {
            return false;
        };
        pvz_ui::almanac::AlmanacContext::has_finished_adventure(self)
            && (player.finished_adventure >= 2
                || player.level
                    >= pvz_core::zombie_defs::zombie_def(pvz_core::enums::ZombieType::ZombieYeti)
                        .map(|d| d.starting_level)
                        .unwrap_or(99))
    }

    /// ref: the `gZombieDefeated` table `AlmanacInitForPlayer` rebuilds from
    /// the profile's kill counters (AlmanacDialog.cpp:684-693).
    fn zombie_defeated(&self, zombie: pvz_core::enums::ZombieType) -> bool {
        self.almanac_state.zombie_defeated[zombie as usize]
    }
}

/// The shell's answers to the store when the caller has nothing to route.
///
/// The real shell (the app) uses its own implementation so sounds, the profile
/// write and the achievement reach the outside world; this one keeps the pure
/// scene machine (tests, headless replay) working without a window.
#[derive(Debug, Default)]
pub struct NullStoreResponses;

impl pvz_ui::store::StoreResponses for NullStoreResponses {
    fn play_sound(&mut self, _sound: pvz_ui::store::StoreSound) {}
    fn crazy_dave_talk(&mut self, _message_index: i32) {}
    fn advance_crazy_dave_text(&mut self) -> bool {
        false
    }
    fn crazy_dave_stop(&mut self) {}
    fn set_cursor(&mut self, _hand: bool) {}
    fn seed_bank_update_width(&mut self) {}
    fn seed_chooser_update_after_purchase(&mut self) {}
    fn write_user_config(&mut self) {}
    fn give_achievement_morticulturalist(&mut self) {}
    fn add_coins(&mut self, _amount: i32) {}
    fn crazy_dave_enter(&mut self) {}
    fn set_needs_magic_taco_reward(&mut self, _value: bool) {}
}

impl pvz_ui::store::StoreContext for AppSession {
    fn is_trial_stage_locked(&self) -> bool {
        self.trial_locked
    }

    fn has_finished_adventure(&self) -> bool {
        self.player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false)
    }

    fn player_level(&self) -> i32 {
        self.player.as_ref().map(|p| p.level).unwrap_or(0)
    }

    fn coins(&self) -> i32 {
        self.player.as_ref().map(|p| p.coins).unwrap_or(0)
    }

    fn purchase(&self, item: pvz_core::enums::StoreItem) -> u32 {
        self.player
            .as_ref()
            .and_then(|p| p.purchases.get(item as usize))
            .copied()
            .unwrap_or(0)
    }

    fn needs_magic_taco_reward(&self) -> bool {
        self.player
            .as_ref()
            .map(|p| p.needs_magic_taco_reward != 0)
            .unwrap_or(false)
    }

    fn is_night(&self) -> bool {
        self.board
            .as_ref()
            .map(|b| b.base.background == pvz_core::enums::BackgroundType::Background2Night)
            .unwrap_or(false)
    }

    fn cheat_keys(&self) -> bool {
        self.cheat_keys
    }

    fn is_in_demo_mode(&self) -> bool {
        false
    }

    fn updates_since_open(&self) -> u32 {
        self.scene_age.max(0) as u32
    }

    fn potted_plants(&self) -> &[pvz_core::save::player::PottedPlant] {
        match self.player.as_ref() {
            Some(p) => &p.potted_plants,
            None => &[],
        }
    }

    fn zen_garden_full(&self) -> bool {
        self.potted_plants().len() >= 32
    }

    fn add_potted_plant(&mut self, plant: pvz_core::save::player::PottedPlant) {
        if let Some(p) = self.player.as_mut() {
            p.potted_plants.push(plant);
        }
        // ref: ZenGarden::AddPottedPlant (385-404) -- inside the garden the
        // record is placed at once (the store buys a plant while the board is
        // open, and the board owns the profile copy until the next sync)
        if self.zen_active() {
            if let Some(board) = self.board.as_mut() {
                let garden = board.zen.garden_type;
                let clock = board.zen.clock;
                let mut rng = board.rand.clone();
                let mut events = Vec::new();
                let index =
                    pvz_core::zen_garden::add_potted_plant(board, &plant, &mut rng, &mut events);
                board.rand = rng;
                if board
                    .zen
                    .plants
                    .get(index)
                    .is_some_and(|p| p.which_zen_garden == garden)
                {
                    pvz_core::zen_runtime::place_potted_plant(board, index);
                }
                pvz_core::zen_runtime::apply_zen_events(board, clock, events);
            }
        }
    }

    fn has_seed_type(&self, seed: pvz_core::enums::SeedType) -> bool {
        pvz_ui::seed_chooser::ChooserContext::has_seed_type(self, seed)
    }

    fn rand(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        self.app_rng.next_bounded(bound as u32) as i32
    }

    fn days_since_2000(&self) -> i32 {
        (self.now_time() / 86_400) as i32 - 10_957
    }

    fn now_time(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64
    }

    fn crazy_dave_state(&self) -> pvz_core::enums::CrazyDaveState {
        self.crazy_dave.state
    }

    fn crazy_dave_message_index(&self) -> i32 {
        self.crazy_dave.message_index
    }

    fn dave_voice_playing(&self) -> bool {
        self.crazy_dave.pending_foley != pvz_ui::crazy_dave::DaveFoley::None
    }

    fn last_mouse_local(&self) -> (i32, i32) {
        self.pointer
    }

    fn set_purchase(&mut self, item: pvz_core::enums::StoreItem, value: u32) {
        if let Some(p) = self.player.as_mut() {
            let idx = item as usize;
            if idx < p.purchases.len() {
                p.purchases[idx] = value;
            }
        }
    }

    fn set_challenge_record(&mut self, index: usize, value: u32) {
        if let Some(p) = self.player.as_mut() {
            if index < p.challenge_records.len() {
                p.challenge_records[index] = value;
            }
        }
    }
}

/// Pick the music tune for a board, mirroring Music::StartGameMusic
/// (Music.cpp:591-622). None means "stop all music" (stormy night).
fn start_game_music_tune(board: &Board) -> Option<MusicTune> {
    use pvz_core::enums::GameMode;
    let mode = board.game_mode;
    let level = board.level();
    let stage = board.stage;
    let adventure = mode == GameMode::GamemodeAdventure;
    let final_boss = mode == GameMode::GamemodeChallengeFinalBoss || (adventure && level == 50);
    let wallnut_bowling = mode == GameMode::GamemodeChallengeWallnutBowling
        || mode == GameMode::GamemodeChallengeWallnutBowling2
        || (adventure && level == 5);
    let whack = mode == GameMode::GamemodeChallengeWhackAZombie || (adventure && level == 15);
    let little = mode == GameMode::GamemodeChallengeLittleTrouble || (adventure && level == 25);
    let bungee = mode == GameMode::GamemodeChallengeBungeeBlitz || (adventure && level == 45);
    let stormy = mode == GameMode::GamemodeChallengeStormyNight || (adventure && level == 40);
    let scary = (mode as i32 >= GameMode::GamemodeScaryPotter1 as i32
        && mode as i32 <= GameMode::GamemodeScaryPotterEndless as i32)
        || (adventure && level == 35);
    let izombie = mode as i32 >= GameMode::GamemodePuzzleIZombie1 as i32
        && mode as i32 <= GameMode::GamemodePuzzleIZombieEndless as i32;

    if mode == GameMode::GamemodeChallengeZenGarden || mode == GameMode::GamemodeTreeOfWisdom {
        return Some(MusicTune::ZenGarden);
    }
    if final_boss {
        return Some(MusicTune::FinalBossBrainiacManiac);
    }
    if wallnut_bowling || whack || little || bungee || mode == GameMode::GamemodeChallengeSpeed {
        return Some(MusicTune::MinigameLoonboon);
    }
    if (adventure && (level == 10 || level == 20 || level == 30))
        || mode == GameMode::GamemodeChallengeColumn
    {
        return Some(MusicTune::Conveyer);
    }
    if stormy {
        return None; // StopAllMusic
    }
    if scary || izombie {
        return Some(MusicTune::PuzzleCerebrawl);
    }
    if stage.is_night {
        if stage.has_pool {
            return Some(MusicTune::FogRigorMormist);
        }
        return Some(MusicTune::NightMoongrains);
    }
    if stage.has_6_rows() {
        return Some(MusicTune::PoolWateryGraves);
    }
    if stage.has_roof {
        return Some(MusicTune::RoofGrazeTheRoof);
    }
    Some(MusicTune::DayGrasswalk)
}

/// ref: ZenGarden.cpp 289-290 -- mNowTime = GetNowTime(); mNowTM = localtime().
/// The core's day comparisons use the civil day number, so the broken-down
/// tm fields stay zero.
fn zen_wall_clock() -> pvz_core::zen_garden::ZenClock {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    pvz_core::zen_garden::ZenClock {
        now,
        tm_year: 0,
        tm_yday: 0,
    }
}

/// ref: the MessageStyle each zen advice key is shown with (ZenGarden.cpp).
fn zen_advice_style(key: &str) -> pvz_core::enums::MessageStyle {
    use pvz_core::enums::MessageStyle as S;
    match key {
        "[ADVICE_ZEN_GARDEN_KEEP_WATERING]"
        | "[ADVICE_ZEN_GARDEN_PICK_UP_WATER]"
        | "[ADVICE_ZEN_GARDEN_WATER_PLANT]"
        | "[ADVICE_ZEN_GARDEN_FERTILIZE]" => S::MessageStyleZenGardenLong,
        "[ADVICE_ZEN_GARDEN_CONTINUE_ADVENTURE]"
        | "[ADVICE_ZEN_GARDEN_NEED_MORE_FERTILIZER]"
        | "[ADVICE_NEED_WHEELBARROW]"
        | "[ZEN_ONLY_AQUATIC_PLANTS]" => S::MessageStyleHintTallFast,
        "[ADVICE_STINKY_SLEEPING]" => S::MessageStyleHintLong,
        "[ADVICE_ZEN_GARDEN_VISIT_STORE]" => S::MessageStyleHintTallLong,
        _ => S::MessageStyleHintFast,
    }
}
