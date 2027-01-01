//! PvZ-Portable Rust rewrite — application entry.
//!
//! The window shell only: it owns the wgpu surface and the event loop, and
//! delegates everything else to the lib:
//!
//! * [pvz_app::assets] registers every image `properties/resources.xml`
//!   declares (with its `rows`/`cols` grid) and decodes textures lazily,
//! * [pvz_app::render] turns the active scene into a `pvz_render::RenderList`,
//! * [pvz_app::scene] runs the title -> selector -> board flow.
//!
//! Nothing in this file decides what a scene looks like; it uploads the
//! textures a finished list references and submits it.

use anyhow::Result;
use pvz_app::assets::AssetStore;
use pvz_app::clock::LogicClock;
use std::path::PathBuf;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// Canvas size the reanimation is centered in (C++ board units).
// the game canvas; the window presents it through an inset 4:3 viewport
const CANVAS_W: f32 = 800.0;
const CANVAS_H: f32 = 600.0;

/// Runtime GPU state created once the window exists.
struct AppWindow {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: pvz_render::Renderer,
}

struct App {
    /// the window handle, kept so the redraw loop can request the next frame
    window: Option<std::sync::Arc<Window>>,
    window_state: Option<AppWindow>,
    /// every image resources.xml declares, plus the decoded textures
    assets: AssetStore,
    /// the kira-backed audio endpoint (sound + music); silent with no device
    audio: pvz_app::audio::AudioSystem,
    frame_counter: u64,
    /// Turns elapsed wall time into logic ticks.
    ///
    /// // ref: mUpdateFTimeAcc (SexyAppBase.cpp:2492-2507) -- the C++ feeds
    /// the accumulator the real elapsed milliseconds and runs one 10 ms logic
    /// update per accumulated tick, so the game runs at a fixed 100 Hz no
    /// matter what the display does. The port used to hard-code "one tick per
    /// 6 redraws", which assumed 60 fps and ran the game at 25 Hz on a 151 fps
    /// display -- a quarter of the original speed.
    clock: LogicClock,
    /// When the clock last sampled the wall time.
    last_tick_time: Instant,
    /// the M5 scene machine (title -> selector -> intro -> chooser -> playing)
    scene: pvz_app::scene::AppSession,
    /// the persisted settings loaded from registry.regemu (M6)
    settings: pvz_core::settings::Settings,
    /// the resolved app-data directory the settings and saves live in
    data_dir: PathBuf,
    /// set once the settings were written on shutdown, so the exit path and
    /// the CloseRequested handler cannot double-write
    settings_saved: bool,
    /// the recording session resolved at startup (M7: ref WriteDemoBuffer)
    demo_mode: pvz_app::demo::SessionMode,
    /// the live recorder; None while playing back or with no demo switch
    demo_recorder: Option<pvz_core::demo::DemoRecorder>,
    /// the live playback cursor
    demo_player: Option<pvz_core::demo::DemoPlayer>,
    /// the scene observed on the previous tick, for one-shot change logging
    last_scene: Option<pvz_app::scene::Scene>,
    /// the last cursor position in window pixels (CanvasMoved feeds it)
    last_mouse: (f64, f64),
    /// set when the quit box was confirmed; the loop exits on the next tick
    quit_requested: bool,
    /// developer tools (-debug)
    debug: pvz_app::debug::DebugTools,
    /// the previous press, for the double-click count the user dialog needs
    /// // ref: WidgetManager::MouseDown's `theClickCount`
    last_click: Option<(Instant, (i32, i32))>,
}

/// Side effects the store host collected during one call.
#[derive(Debug, Default)]
struct StoreEffects {
    sounds: Vec<pvz_ui::store::StoreSound>,
    stop_dave_voice: bool,
    cursor_hand: Option<bool>,
    write_user: bool,
    morticulturalist: bool,
}

/// The app's store host: the same object answers the store's reads and applies
/// its side effects, so "advance Dave's line" updates the message index the
/// store reads back on its next step (the C++ has both on LawnApp).
struct StoreAppHost<'a> {
    session: &'a mut pvz_app::scene::AppSession,
    strings: &'a pvz_asset::StringTable,
    effects: StoreEffects,
    dave_voice_playing: bool,
}

impl pvz_ui::store::StoreContext for StoreAppHost<'_> {
    fn is_trial_stage_locked(&self) -> bool {
        self.session.trial_locked
    }
    fn has_finished_adventure(&self) -> bool {
        self.session
            .player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false)
    }
    fn player_level(&self) -> i32 {
        self.session.player.as_ref().map(|p| p.level).unwrap_or(0)
    }
    fn coins(&self) -> i32 {
        self.session.player.as_ref().map(|p| p.coins).unwrap_or(0)
    }
    fn purchase(&self, item: pvz_core::enums::StoreItem) -> u32 {
        self.session
            .player
            .as_ref()
            .and_then(|p| p.purchases.get(item as usize))
            .copied()
            .unwrap_or(0)
    }
    fn needs_magic_taco_reward(&self) -> bool {
        self.session
            .player
            .as_ref()
            .map(|p| p.needs_magic_taco_reward != 0)
            .unwrap_or(false)
    }
    fn is_night(&self) -> bool {
        self.session
            .board
            .as_ref()
            .map(|b| b.base.background == pvz_core::enums::BackgroundType::Background2Night)
            .unwrap_or(false)
    }
    fn cheat_keys(&self) -> bool {
        self.session.cheat_keys
    }
    fn is_in_demo_mode(&self) -> bool {
        false
    }
    fn updates_since_open(&self) -> u32 {
        self.session.scene_age.max(0) as u32
    }
    fn potted_plants(&self) -> &[pvz_core::save::player::PottedPlant] {
        match self.session.player.as_ref() {
            Some(p) => &p.potted_plants,
            None => &[],
        }
    }
    fn zen_garden_full(&self) -> bool {
        self.potted_plants().len() >= 32
    }
    fn add_potted_plant(&mut self, plant: pvz_core::save::player::PottedPlant) {
        if let Some(p) = self.session.player.as_mut() {
            p.potted_plants.push(plant);
        }
    }
    fn has_seed_type(&self, seed: pvz_core::enums::SeedType) -> bool {
        <pvz_app::scene::AppSession as pvz_ui::seed_chooser::ChooserContext>::has_seed_type(
            self.session, seed,
        )
    }
    fn rand(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            0
        } else {
            self.session.app_rng.next_bounded(bound as u32) as i32
        }
    }
    fn days_since_2000(&self) -> i32 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        (now / 86_400) as i32 - 10_957
    }
    fn now_time(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64
    }
    fn crazy_dave_state(&self) -> pvz_core::enums::CrazyDaveState {
        self.session.crazy_dave.state
    }
    fn crazy_dave_message_index(&self) -> i32 {
        self.session.crazy_dave.message_index
    }
    fn dave_voice_playing(&self) -> bool {
        self.dave_voice_playing
    }
    fn last_mouse_local(&self) -> (i32, i32) {
        self.session.pointer
    }
    fn set_purchase(&mut self, item: pvz_core::enums::StoreItem, value: u32) {
        if let Some(p) = self.session.player.as_mut() {
            let idx = item as usize;
            if idx < p.purchases.len() {
                p.purchases[idx] = value;
            }
        }
    }
    fn set_challenge_record(&mut self, index: usize, value: u32) {
        if let Some(p) = self.session.player.as_mut() {
            if index < p.challenge_records.len() {
                p.challenge_records[index] = value;
            }
        }
    }
}

impl pvz_ui::store::StoreResponses for StoreAppHost<'_> {
    fn play_sound(&mut self, sound: pvz_ui::store::StoreSound) {
        self.effects.sounds.push(sound);
    }
    fn crazy_dave_talk(&mut self, message_index: i32) {
        self.session.talk_dave_index(message_index, self.strings);
    }
    fn advance_crazy_dave_text(&mut self) -> bool {
        self.session.advance_dave_text_index(self.strings)
    }
    fn crazy_dave_stop(&mut self) {
        self.session.crazy_dave.stop_talking(false);
        self.effects.stop_dave_voice = true;
    }
    fn set_cursor(&mut self, hand: bool) {
        self.effects.cursor_hand = Some(hand);
    }
    fn seed_bank_update_width(&mut self) {
        self.session.update_seed_bank_width();
    }
    fn seed_chooser_update_after_purchase(&mut self) {
        self.session.update_chooser_after_purchase();
    }
    fn write_user_config(&mut self) {
        self.effects.write_user = true;
    }
    fn give_achievement_morticulturalist(&mut self) {
        self.effects.morticulturalist = true;
    }
    fn add_coins(&mut self, amount: i32) {
        // ref: PlayerInfo::AddCoins (PlayerInfo.cpp:301-305)
        if let Some(p) = self.session.player.as_mut() {
            p.coins = (p.coins + amount).clamp(0, 99_999);
        }
    }
    fn crazy_dave_enter(&mut self) {
        self.session.crazy_dave_enter();
    }
    fn set_needs_magic_taco_reward(&mut self, value: bool) {
        if let Some(p) = self.session.player.as_mut() {
            p.needs_magic_taco_reward = if value { 1 } else { 0 };
        }
    }
}

/// Minimal CoinBoard for the store's coin drops (the magic-taco diamond).
struct StoreCoinBoard {
    mode: pvz_core::enums::GameMode,
    coins_delta: i32,
    diamonds: i32,
}

impl pvz_core::coin::CoinBoard for StoreCoinBoard {
    fn game_mode(&self) -> pvz_core::enums::GameMode {
        self.mode
    }
    fn store_dialog_open(&self) -> bool {
        true
    }
    fn crazy_dave_talking(&self) -> bool {
        false
    }
    fn last_stand_onslaught(&self) -> bool {
        false
    }
    fn add_sun_money(&mut self, _amount: i32) {}
    fn add_money(&mut self, amount: i32) {
        self.coins_delta += amount;
    }
    fn add_diamond(&mut self) {
        self.diamonds += 1;
    }
    fn rand_range_f32(&mut self, min: f32, max: f32) -> f32 {
        (min + max) * 0.5
    }
    fn on_level_award_collected(&mut self) {}
    fn add_particle(
        &mut self,
        _effect: pvz_core::enums::ParticleEffect,
        _x: f32,
        _y: f32,
        _render_order: i32,
    ) {
    }
    fn is_first_coin_of_night_lesson(&self) -> bool {
        false
    }
}

impl App {
    fn new(
        pak_path: Option<PathBuf>,
        res_dir: PathBuf,
        settings: pvz_core::settings::Settings,
        data_dir: PathBuf,
        demo_mode: pvz_app::demo::SessionMode,
        display_partner_logo: bool,
    ) -> Result<Self> {
        // ref: LawnApp::LawnApp (1177-1183) -- parse resources.xml, then let the
        // resource manager load groups on demand. The port registers every
        // declared image up front (metadata only, with its rows/cols grid) and
        // decodes pixels lazily, which is the same split.
        //
        // The resource folder is passed too: some manifest images live only on
        // disk (properties/partner_logo.jpg is not a pak entry).
        let assets = AssetStore::open_with_dir(pak_path.as_deref(), Some(res_dir.as_path()));
        tracing::info!(sprites = assets.sprites().len(), "sprite table registered");
        // ref: LawnApp::Init -- the foley/music system comes up before the
        // title screen, so the selector's sounds are already playable. The
        // backend opens the real device here; a headless machine stays silent.
        let audio = pvz_app::audio::AudioSystem::new(assets.sound_bank());
        tracing::info!(
            sounds = audio.bank_len(),
            live = audio.is_live(),
            "audio ready"
        );
        // ref: LawnApp::Init (1191-1201) -- the profile list loads before the
        // title screen exists, so the selector already knows who is playing
        let store = pvz_app::profile_store::ProfileStore::new(&data_dir);
        // ref: LawnApp.cpp:1194 -- `RegistryReadString("CurUser", ...)`
        let remembered = pvz_app::paths::read_current_user(&data_dir, &settings);
        let mut session = pvz_app::scene::AppSession::new(None, false, false)
            .boot_with_store_and_user(store, remembered.as_deref());
        // ref: TitleScreen::TitleScreen (TitleScreen.cpp:55) -- read from
        // properties/partner.xml rather than a hard-coded false
        session.title.display_partner_logo = display_partner_logo;
        // the options panel reads and writes `session.settings`, while the
        // registry write-back at shutdown reads `App::settings`; boot copies
        // one into the other so the two can never drift apart
        session.settings = settings.clone();
        // ref: `PvzpParticleLoadDefinitions` (PvzpParticle.cpp:203-222) -- the
        // particle definitions load before any scene can spawn an effect
        let particle_source = pvz_asset::ResourceSource {
            pak: assets.pak(),
            dir: Some(res_dir.as_path()),
        };
        let particle_defs = session.load_particle_definitions(&particle_source);
        tracing::info!(particle_defs, "particle definitions loaded");
        Ok(Self {
            window: None,
            window_state: None,
            assets,
            audio,
            frame_counter: 0,
            clock: LogicClock::new(),
            last_tick_time: Instant::now(),
            // ref: LawnApp::LawnApp -- the app boots to SCENE_LOADING (title)
            scene: session,
            settings,
            data_dir,
            settings_saved: false,
            demo_recorder: match &demo_mode {
                pvz_app::demo::SessionMode::Record { .. } => {
                    Some(pvz_core::demo::DemoRecorder::new(4357, 0, 0))
                }
                _ => None,
            },
            demo_mode,
            demo_player: None,
            last_scene: None,
            last_mouse: (0.0, 0.0),
            quit_requested: false,
            debug: Default::default(),
            last_click: None,
        })
    }

    /// ref: SexyAppBase::WriteToRegistry (1082-1093) — volumes, mute, screen
    /// mode, window position, custom cursors, vsync and the clean-exit marker.
    fn persist_settings(&mut self) {
        if self.settings_saved {
            return;
        }
        self.settings_saved = true;
        // the options panel edits `session.settings`; the shell's copy is the
        // one that gets written, so take the session's values back first
        self.settings.music_volume = self.scene.settings.music_volume;
        self.settings.sfx_volume = self.scene.settings.sfx_volume;
        self.settings.is_windowed = self.scene.settings.is_windowed;
        if self.settings.registry_key.is_empty() {
            return;
        }
        match pvz_app::paths::save_settings(&self.data_dir, &self.settings) {
            Ok(bytes) => tracing::info!(
                dir = %self.data_dir.display(),
                bytes,
                "settings saved"
            ),
            Err(err) => tracing::warn!(%err, "could not save settings"),
        }
    }

    /// ref: `LawnApp::WriteCurrentUserConfig` -- remember the active profile
    /// name under `CurUser` so the next launch resumes it.
    fn persist_current_user(&mut self) {
        let Some(player) = self.scene.player.as_ref() else {
            return;
        };
        if self.settings.registry_key.is_empty() {
            return;
        }
        let mut registry = pvz_core::save::registry::Registry::new();
        self.settings
            .write_current_user(&mut registry, &player.name);
        if let Err(err) = std::fs::create_dir_all(&self.data_dir) {
            tracing::warn!(%err, "could not create the data directory");
            return;
        }
        let bytes = registry.to_bytes();
        if let Err(err) = std::fs::write(
            pvz_app::paths::app_data_path(&self.data_dir, pvz_app::paths::REGISTRY_FILE),
            &bytes,
        ) {
            tracing::warn!(%err, "could not remember the current user");
        }
    }

    /// ref: SexyAppBase::WriteDemoBuffer (626-683) -- write the recording and
    /// run the retention sweep, both only when a record session is active.
    fn persist_demo(&mut self, dir: &std::path::Path) -> Result<()> {
        let Some(recorder) = self.demo_recorder.take() else {
            return Ok(());
        };
        let listing = pvz_app::demo::list_demo_dir(dir);
        match pvz_app::demo::save_session(&self.demo_mode, &recorder, dir, &listing) {
            Ok(Some(path)) => tracing::info!(path = %path.display(), "demo saved"),
            Ok(None) => {}
            Err(err) => tracing::warn!(%err, "could not save the demo"),
        }
        Ok(())
    }

    /// One 10 ms logic tick: the scene update, plus the demo record/playback
    /// bookend of that same tick.
    ///
    /// ref: SexyAppBase::ProcessDemo (2047-2218) -- the demo cursor advances on
    /// the update count, and a recorded session writes a timing block for every
    /// input it captures.
    /// Route the scene's audio events to the kira endpoint.
    ///
    /// // ref: LawnApp::PlaySample / PlayFoley (LawnApp.cpp) + Music::PlayMusic
    /// (Music.cpp) -- the C++ calls these straight from the update code; the
    /// port collects them as `SceneEvent`s and applies them here, so the scene
    /// machine stays headless.
    fn apply_scene_events(&mut self, events: &[pvz_app::scene::SceneEvent]) {
        use pvz_app::scene::SceneEvent;
        for event in events {
            match event {
                SceneEvent::Sound(name) => self.audio.play(name),
                SceneEvent::MusicChange(name) => self.audio.music(name),
                // C++ only reaches PlayMusic through MakeSureMusicIsPlaying,
                // which keeps an already-running tune and its position.
                SceneEvent::Tune(tune) => self.audio.make_sure_music_playing(*tune),
                // ref: MakeSureMusicIsPlaying -- idempotent, so repeated sends
                // (the selector holds the title theme each tick) never re-decode.
                SceneEvent::EnsureTune(tune) => self.audio.make_sure_music_playing(*tune),
                // ref: CutScene.cpp:1202-1224 -- FOLEY_DIGGER while the sod rolls
                SceneEvent::SodRollStarted => self.audio.play("FOLEY_DIGGER"),
                SceneEvent::SodRollEnded => {
                    self.audio.stop_foley(pvz_app::audio::FoleyType::Digger)
                }
                // ref: CutScene.cpp:1306-1314 -- SOUND_READYSETPLANT
                SceneEvent::ReadySetPlant => self.audio.play("SOUND_READYSETPLANT"),
                // ref: CutScene.cpp:1312/1319, 2242 -- FadeOut(150/200/250)
                SceneEvent::MusicFadeOut(ticks) => self.audio.fade_out_music(*ticks),
                // ref: CutScene::AnimateBoard (1117-1122) -- Dave starts a
                // numbered line; the session cannot read the string table, so
                // the shell hands it in here
                SceneEvent::DaveTalk(index) => {
                    let strings = self.assets.strings();
                    self.scene.start_dave_dialog(*index, strings);
                }
                _ => {}
            }
        }
        // the dialog script's own side effects (music, the bungee scream, a
        // profile write) ride on the session instead of the event list
        if let Some(music) = self.scene.pending_music.take() {
            self.audio.music(music);
        }
        if let Some(tune) = self.scene.pending_tune.take() {
            self.audio.make_sure_music_playing(tune);
        }
        for sound in std::mem::take(&mut self.scene.pending_sounds) {
            self.audio.play(sound);
        }
        // ref: CutScene::CancelIntro (1038) -- StopFoley(FOLEY_DIGGER)
        if std::mem::take(&mut self.scene.pending_stop_digger_foley) {
            self.audio.stop_foley(pvz_app::audio::FoleyType::Digger);
        }
        if std::mem::take(&mut self.scene.pending_user_write) {
            self.scene.persist_player();
            self.persist_current_user();
        }
        // ref: Board::Pause (Board.cpp:4661-4662) -- the audible half of the
        // pause menu: GamePause + GameMusicPause freeze (or wake) the foley
        // and the background tune where they stopped.
        if let Some(paused) = self.scene.pending_game_pause.take() {
            self.audio.game_pause(paused);
        }
        // ref: PvzpFoley::CancelPausedFoley -- a paused board thrown away by
        // Restart / Main Menu drops its frozen foley instead of resuming it.
        if std::mem::take(&mut self.scene.pending_cancel_paused_foley) {
            self.audio.cancel_paused_foley();
        }
    }

    /// The pointer's shape over the board.
    /// // ref: Board::UpdateCursor (Board.cpp:2902-3001) -- the hand over
    /// anything clickable, the arrow everywhere else. The widget-manager side
    /// of the rule (dialogs, the seed chooser) is handled by the scene arms
    /// above, so this only runs for the two board scenes.
    fn update_board_cursor(&mut self, mx: i32, my: i32) {
        // ref: Board::UpdateCursor's CURSOR_NONE case (2993-2996) -- the
        // whack-a-zombie hammer hides the OS pointer; every other state and
        // scene shows it again.
        if let Some(window) = self.window.as_ref() {
            window.set_cursor_visible(true);
        }
        // ref: WidgetManager::MouseMove + ButtonWidget::Update -- while the
        // saved-game box is up it owns the cursor: the hand appears over its
        // three plates and nowhere else, even though the board paints behind
        if let Some(dialog) = self.scene.continue_dialog.as_ref() {
            let hand = dialog
                .box_dialog
                .yes_button
                .is_some_and(|button| button.contains(mx, my))
                || dialog
                    .box_dialog
                    .no_button
                    .is_some_and(|button| button.contains(mx, my))
                || dialog.new_game.contains(mx, my);
            if let Some(window) = self.window.as_ref() {
                window.set_cursor(if hand {
                    winit::window::CursorIcon::Pointer
                } else {
                    winit::window::CursorIcon::Default
                });
            }
            return;
        }
        // ref: ImitaterDialog::UpdateCursor (67-78) -- the hand over a card the
        // level allows copying
        if self.scene.scene == pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Imitater)
        {
            let hand = pvz_app::scene::imitater_wants_hand(&self.scene, mx, my);
            if let Some(window) = self.window.as_ref() {
                window.set_cursor(if hand {
                    winit::window::CursorIcon::Pointer
                } else {
                    winit::window::CursorIcon::Default
                });
            }
            return;
        }
        // ref: SeedChooserScreen::UpdateCursor (494-511) -- the chooser owns the
        // cursor while it is up: the hand over a pickable packet or a live
        // button, the arrow everywhere else
        if self.scene.scene == pvz_app::scene::Scene::SeedChoosing {
            let hand = self
                .scene
                .chooser
                .as_ref()
                .map(|chooser| chooser.wants_hand_cursor(&self.scene, mx, my))
                .unwrap_or(false);
            if let Some(window) = self.window.as_ref() {
                window.set_cursor(if hand {
                    winit::window::CursorIcon::Pointer
                } else {
                    winit::window::CursorIcon::Default
                });
            }
            return;
        }
        if !matches!(
            self.scene.scene,
            pvz_app::scene::Scene::Playing | pvz_app::scene::Scene::LevelIntro
        ) {
            return;
        }
        if self.scene.zen_active() {
            // ref: Board::UpdateMousePosition (3099-3143) -- keep the garden's
            // pointer and highlights in step with the cursor
            if let Some(board) = self.scene.board.as_mut() {
                pvz_core::zen_runtime::zen_mouse_move(board, mx, my);
            }
        }
        let main_menu = matches!(
            self.scene.game_mode,
            pvz_core::enums::GameMode::GamemodeChallengeZenGarden
                | pvz_core::enums::GameMode::GamemodeTreeOfWisdom
        );
        let over_menu_button = self.scene.menu_button_visible
            && !self.scene.menu_button_disabled
            && pvz_ui::board_hud::menu_button_hit(mx, my, main_menu);
        let shovel = self.scene.board.as_ref().map(|_| {
            pvz_core::rect::Rect::new(
                self.scene.shovel_button.x,
                self.scene.shovel_button.y,
                self.scene.shovel_button.width,
                self.scene.shovel_button.height,
            )
        });
        if self.scene.scene == pvz_app::scene::Scene::Playing {
            if let Some(board) = self.scene.board.as_mut() {
                pvz_core::gameplay::update_scary_pot_highlight(board, mx, my);
            }
        }
        let Some(kind) =
            self.scene.board.as_ref().map(|board| {
                pvz_core::gameplay::cursor_kind(board, mx, my, over_menu_button, shovel)
            })
        else {
            return;
        };
        if let Some(window) = self.window.as_ref() {
            match kind {
                pvz_core::gameplay::CursorKind::Hand => {
                    window.set_cursor(winit::window::CursorIcon::Pointer)
                }
                pvz_core::gameplay::CursorKind::Arrow => {
                    window.set_cursor(winit::window::CursorIcon::Default)
                }
                pvz_core::gameplay::CursorKind::Hidden => window.set_cursor_visible(false),
            }
        }
    }

    /// ref: Board::UpdateMousePosition (Board.cpp:3099-3116) -- reset and apply
    /// the plant highlights from the last pointer once per board tick. `x`/`y`
    /// are board-local (mLastMouseX - mX).
    fn update_board_plant_highlight(&mut self) {
        if !matches!(
            self.scene.scene,
            pvz_app::scene::Scene::Playing
                | pvz_app::scene::Scene::LevelIntro
                | pvz_app::scene::Scene::SeedChoosing
        ) {
            return;
        }
        let (mx, my) = self.canvas_mouse();
        let Some(board) = self.scene.board.as_mut() else {
            return;
        };
        let x = mx - board.offset_x;
        let y = my - board.offset_y;
        pvz_core::gameplay::update_plant_highlight(board, x, y);
    }
    /// Keep the session's shovel-plate rect in step with the loaded art.
    /// // ref: Board::GetShovelButtonRect (Board.cpp:1278-1286)
    ///
    /// The tutorial's arrow and its hit test measure against the plate, and
    /// the size is IMAGE_SHOVELBANK's, so the shell resolves it here -- the
    /// same helper the draw path uses.
    fn refresh_shovel_button(&mut self) {
        self.assets
            .ensure_resolved(pvz_ui::board_hud::IMAGE_SHOVELBANK);
        let rect = self
            .scene
            .board
            .as_ref()
            .and_then(|board| pvz_app::render::shovel_button_rect(&self.assets, board));
        self.scene.shovel_button = match rect {
            Some(rect) => pvz_core::gameplay::ShovelButtonRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            },
            None => pvz_core::gameplay::ShovelButtonRect::default(),
        };
    }

    /// Advance the audio scheduler and keep its volumes on the live settings.
    fn audio_tick(&mut self) {
        // ref: SetMusicVolume / SetSfxVolume (SexyAppBase.cpp:4066-4085) apply
        // `(mMuteCount > 0) ? 0 : volume`, not the raw slider values.
        let music = self.scene.settings.effective_music_volume() as f32;
        let sfx = self.scene.settings.effective_sfx_volume() as f32;
        self.audio.set_volumes(music, sfx);
        // ref: Music::UpdateMusicBurst (Music.cpp:418) reads
        // mBoard->CountZombiesOnScreen(); 0 while no board is active.
        let zombies = self
            .scene
            .board
            .as_ref()
            .map(|b| b.count_zombies_on_screen())
            .unwrap_or(0);
        self.audio.set_zombies_on_screen(zombies);
        self.audio.tick();
    }

    fn logic_tick(&mut self) {
        // ref: LawnApp::Update -- the foley scheduler releases finished
        // instances and ages its too-recent window every logic tick
        self.audio_tick();
        if let Some(recorder) = &mut self.demo_recorder {
            recorder.update_count = recorder.update_count.wrapping_add(1);
        }
        if let Some(player) = &mut self.demo_player {
            player.advance_tick();
        }

        // ref: LawnApp.cpp:1637-1651 -- the loader art loads before the title
        // screen starts drawing; once it is in, mLoaderScreenIsLoaded unlocks
        // the backdrop, the logo drop and the loading bar.
        if !self.scene.title.loader_screen_loaded && self.assets.load_loader_bar() {
            self.scene.title.loader_screen_loaded = true;
            tracing::info!("loader screen ready");
        }

        // ref: GetLoadingThreadProgress -- the C++ reports the background load
        // thread's real progress. The port loads synchronously, so progress is
        // 0 until the loader art is in and 1 afterwards; passing 1.0 up front
        // would let the title screen skip its whole logo sequence.
        let progress = if self.scene.title.loader_screen_loaded {
            1.0
        } else {
            0.0
        };

        self.note_scene();
        self.refresh_shovel_button();
        let mut events = Vec::new();
        // ref: Board::Update (5712-5718) -- a paused board returns before the
        // effect system and the entity arrays tick, so the level's animations
        // freeze while the options box is up. The board's `paused` flag is the
        // one source for both halves (Board::Pause, Board.cpp:4648-4669).
        let board_paused = self
            .scene
            .board
            .as_ref()
            .is_some_and(|board| board.base.paused);
        self.assets.update_reanim_instances(board_paused);
        // ref: GameSelector::Update 898 -- the backdrop reanimation advances
        // every tick (the slide-in animation + the held doors)
        //
        // The advance goes through `advance_selector_backdrop`, which never
        // loads the backdrop: loading it here would start `anim_idle`, which
        // draws no background, and the selector would lose its sky, hills
        // and lawn. The draw path owns the choice of animation (`anim_open`);
        // the tick only advances what is already playing.
        // The options dialog is a modal over the selector (LawnApp.cpp:610-618),
        // so its backdrop keeps animating while the panel is up.
        let options_over_selector = self.scene.scene
            == pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Options)
            && self.scene.board.is_none();
        if self.scene.scene == pvz_app::scene::Scene::Selector || options_over_selector {
            self.assets
                .advance_selector_backdrop(pvz_app::render::SELECTOR_REANIM);
        }
        pvz_app::scene::tick(&mut self.scene, progress, &mut events);
        // ref: Board::Update (5702) -> Board::UpdateMousePosition (3099-3193) --
        // the plant highlight pass runs every board tick against the pointer
        self.update_board_plant_highlight();
        // ref: SeedChooserScreen::Update (542) -- ShowToolTip runs every frame
        // the chooser is up (it needs the decoded fonts, which live in the
        // asset store)
        if self.scene.scene == pvz_app::scene::Scene::SeedChoosing && self.scene.chooser.is_some() {
            pvz_app::scene::tick_chooser_tooltip(&mut self.scene, &self.assets);
        }
        // ref: Board::UpdateToolTip (Board.cpp:3195-3561) -- the in-level seed
        // bank shows the same box the chooser does: the plant's name under the
        // card, plus the reason the card cannot be used right now
        if self.scene.scene == pvz_app::scene::Scene::Playing {
            pvz_app::scene::tick_board_tooltip(&mut self.scene, &self.assets);
        }
        // ref: ImitaterDialog::Update (80-85) -- CalcSize with the real fonts,
        // then ShowToolTip, every frame the box is up
        if self.scene.scene == pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Imitater)
        {
            pvz_app::scene::settle_imitater_dialog(&mut self.scene, &self.assets);
            pvz_app::scene::tick_imitater_tooltip(&mut self.scene, &self.assets);
        }
        // ref: `LawnApp::AddPvzpParticle` (LawnApp.cpp:2306-2315) -- the logic
        // queued its particle spawns on the board during the tick; the shell
        // owns the effect definitions, so it turns them into systems here.
        if !board_paused {
            self.scene.drain_particle_requests();
        }
        // ref: `LawnApp::UpdateReanimations`'s particle sibling -- the effect
        // system advances every live particle system on the logic tick
        // (PvzpParticle.cpp:737-752), which is what makes the intro's screen
        // flash fade out and die on schedule.
        if !board_paused {
            self.scene.update_particles();
        }
        // ref: the PlaySample/PlayFoley/Music calls the scene collected --
        // route every sound/music event to the kira endpoint now
        self.apply_scene_events(&events);
        // ref: StoreScreen::Update (640-791) -- the store is a dialog the C++
        // widget manager ticks every frame; drive it from the shell here.
        self.tick_store();
        // ref: EditWidget's blink counter -- the caret toggles on the logic
        // tick, not on the frame rate
        if let Some(dialog) = self.scene.new_user_dialog.as_mut() {
            dialog.tick();
        }
        self.note_scene();

        // ref: the `Animate()` call in the C++ entity updates (Zombie.cpp:4368,
        // Plant.cpp:2870) -- the board entities' reanimations advance with the
        // logic tick. Without this the zombies stand still even though their
        // positions move.
        if !board_paused {
            if let Some(board) = self.scene.board.as_mut() {
            // ref: Zombie::Animate (4993-4997) -- the chew foley fires when the
            // eating reanimation's hand keyframe is crossed; the per-entity
            // reanimations advanced this tick, so check the timed events here.
            let chew_sounds = self.assets.advance_entity_reanims(board);
            // ref: Board::DrawGameObjects (Board.cpp:6191-6194) -- finished
            // charred corpse animations are removed from the render list.
            self.assets.retire_charred_reanims(board);
            // ref: Board.cpp:6191-6204 -- finished splash reanimations too.
            self.assets.retire_splash_reanims(board);
            // ref: Board.cpp:6191-6204 -- and the generic AddReanimation
            // one-shots (the digger's rising dirt, the surprise mark).
            self.assets.retire_effect_reanims(board);
                for sound in chew_sounds {
                    self.audio.play(sound);
                }
            }
        }
        // ref: Reanimation::Update (Reanimator.cpp:516-521) -- a particle system
        // attached to a body track follows the track once the reanimation has
        // advanced for this tick
        if !board_paused {
            self.scene.sync_particle_tracks(&mut self.assets);
        }
        // ref: LawnApp::UpdateReanimations (2630-2665) + UpdateCrazyDave
        // (2809-2883) -- Dave's reanimation is not a board entity, so nothing
        // advanced it and his `mLoopCount` stayed 0, which is the value
        // `UpdateCrazyDave` uses to settle the enter/talk/leave loops. He
        // stood frozen mid-entry for the whole level.
        if !board_paused && self.scene.crazy_dave.is_on_screen() {
            if let Some(path) = pvz_core::reanim_defs::reanim_file(
                pvz_core::reanim_defs::ReanimationType::ReanimCrazyDave,
            ) {
                if let Some(reanim) = self.assets.reanim_get_mut(path) {
                    reanim.update();
                }
                self.scene.dave_loop_count = self
                    .assets
                    .reanim_get_mut(path)
                    .map(|reanim| reanim.loop_count)
                    .unwrap_or(0);
            }
        } else {
            self.scene.dave_loop_count = 0;
        }
        // ref: LawnApp::UpdateReanimations (LawnApp.cpp:2630-2665) -- the
        // screen-space reanimations the cut scene added (the sod roll, the
        // Ready-Set-Plant banner) advance on the same tick, and the title bar's
        // sprouts (TitleScreen.cpp:453-492) ride the same list machinery.
        pvz_app::scene::advance_screen_reanims(&mut self.scene, &mut self.assets);
        // ref: CursorObject::Update (49-72) -- the whack-a-zombie hammer
        // reanimation rides the cursor list and advances on the logic tick.
        pvz_app::scene::advance_cursor_reanim(&mut self.scene, &mut self.assets);
        // ref: Challenge::Update (1919-1922) -- the vase-breaker hammer opens
        // its pot once anim_pot_open has played through.
        pvz_app::scene::advance_challenge_mallet(&mut self.scene, &mut self.assets);
        // The title screen must not advance on its own: the C++ waits for the
        // player to press start (TitleScreen.cpp:531-537). `tick` reports
        // `StartPlaying` only once a cutscene is running, so the title never
        // produces it -- but the intro's own end check does, and that is the
        // one transition the shell applies.
        // ref: LawnApp::WriteCurrentUserConfig -- a profile-affecting scene
        // event persists the record and remembers who is playing
        if events.contains(&pvz_app::scene::SceneEvent::PersistProfile) {
            self.scene.persist_player();
            self.persist_current_user();
        }
        if events.contains(&pvz_app::scene::SceneEvent::StartPlaying)
            && self.scene.scene != pvz_app::scene::Scene::Title
        {
            pvz_app::scene::apply_exit(
                &mut self.scene,
                pvz_app::scene::SceneExit::IntroFinished,
                &mut Vec::new(),
            );
        }

        // the playback cursor only delivers once it reaches the recorded tick.
        // The player is taken out so the events can be applied through &mut self.
        let mut reached_end = false;
        let mut drained = Vec::new();
        if let Some(mut player) = self.demo_player.take() {
            while player.ready() {
                let Some(event) = player.next_event() else {
                    break;
                };
                drained.push(event);
                if player.at_end() {
                    reached_end = true;
                    break;
                }
            }
            self.demo_player = Some(player);
        }
        for event in drained {
            self.apply_demo_event(event);
        }
        // ref: 2051-2055 -- a recording with no DEMO_CLOSE ends the app
        if reached_end {
            self.record_demo_close();
        }
        // ref: Board::Update's UpdateCursor calls after a click -- keep the
        // OS pointer in step with the cursor state the tick just produced.
        let (mx, my) = self.canvas_mouse();
        self.update_board_cursor(mx, my);
    }

    /// Apply one decoded demo event to the scene machine.
    ///
    /// The C++ feeds these straight into the WidgetManager; the port has the
    /// same two call sites the scene machine exposes today (a synthetic click on
    /// the left button), and the rest is recorded for the next UI batch.
    fn apply_demo_event(&mut self, event: pvz_core::demo::DemoEvent) {
        use pvz_core::demo::DemoEvent;
        match event {
            DemoEvent::MouseMove { .. } | DemoEvent::Idle => {}
            DemoEvent::MouseButton {
                down: true,
                button: 1,
            } => {
                self.scene_click();
            }
            DemoEvent::Queued(command) => {
                tracing::debug!(?command, "demo game-logic command");
            }
            DemoEvent::Close => {}
            other => {
                tracing::trace!(?other, "demo event");
            }
        }
    }

    /// Log a scene change once, so a headless trace can follow the flow.
    fn note_scene(&mut self) {
        if self.last_scene != Some(self.scene.scene) {
            self.last_scene = Some(self.scene.scene);
            tracing::info!(scene = ?self.scene.scene, "scene change");
        }
    }

    /// Which selector door sits under the point, using the same tracked
    /// positions the click routing uses.
    /// // ref: TrackButton (936-945) + the wood-sign track names (929-930)
    fn selector_door_at(&mut self, mx: i32, my: i32) -> Option<pvz_ui::selector::SelectorButton> {
        // The hover probe only *reads* the backdrop: going through
        // `reanim_mut_with` would switch the running animation back to
        // `anim_open` and restart the whole intro every time the mouse moved
        // (ref: PlayReanim resets mAnimTime).
        let Some(geometry) = self.selector_geometry() else {
            return None;
        };
        pvz_ui::selector::hit_test_door(&geometry.tracks, &geometry.signs, geometry.right, mx, my)
    }

    /// Every tracked position the selector's doors ride on.
    ///
    /// // ref: TrackButton (GameSelector.cpp:919-931) -- eleven doors, each one
    /// moved to a reanimation track's live translation every Update. The four
    /// big mode doors used to be left out of the probe entirely, which is why
    /// they highlighted on hover but ignored the click.
    fn selector_geometry(&mut self) -> Option<pvz_app::render::SelectorGeometry> {
        let show_start = self.scene.selector.show_start_button;
        let reanim = self
            .assets
            .reanim_get_mut(pvz_app::render::SELECTOR_REANIM)?;
        Some(pvz_app::render::SelectorGeometry::read(reanim, show_start))
    }

    /// A key while a modal box or a name field is up. Returns `true` when it
    /// was consumed.
    /// // ref: LawnDialog::KeyDown (214-239) + EditWidget::KeyChar
    fn key_pressed(&mut self, event: &winit::event::KeyEvent) -> bool {
        use winit::keyboard::{Key, NamedKey};
        let code = key_code(event);
        let text = match &event.logical_key {
            Key::Character(chars) => chars.chars().next(),
            _ => None,
        };

        if self.scene.dialog.is_some() {
            let result = self
                .scene
                .dialog
                .as_mut()
                .map(|modal| modal.dialog.key_down(code))
                .unwrap_or(pvz_ui::dialog::DialogResult::Pending);
            if result != pvz_ui::dialog::DialogResult::Pending {
                let intent = self.scene.resolve_dialog(result);
                if intent == pvz_app::scene::DialogIntent::Quit {
                    self.quit_requested = true;
                }
                if let pvz_app::scene::DialogIntent::StoreAnswer { accepted } = intent {
                    self.store_answer(accepted);
                }
            }
            return true;
        }
        // ref: ContinueDialog::KeyDown (120-135) -- escape cancels, return and
        // space continue
        if self.scene.continue_dialog.is_some() {
            let answer = self
                .scene
                .continue_dialog
                .as_mut()
                .map(|dialog| dialog.key_down(code))
                .unwrap_or(pvz_ui::dialog::ContinueAnswer::Pending);
            if answer != pvz_ui::dialog::ContinueAnswer::Pending {
                self.scene.resolve_continue(answer);
            }
            return true;
        }
        if self.scene.new_user_dialog.is_some() {
            let Some(dialog) = self.scene.new_user_dialog.as_mut() else {
                return true;
            };
            if let Some(ch) = text {
                if !matches!(event.logical_key, Key::Named(NamedKey::Space)) {
                    dialog.key_char(ch);
                    return true;
                }
            }
            if matches!(event.logical_key, Key::Named(NamedKey::Space)) {
                dialog.key_char(' ');
                return true;
            }
            if matches!(event.logical_key, Key::Named(NamedKey::Backspace)) {
                dialog.backspace();
                return true;
            }
            // ref: EditWidget::KeyDown (622-628) -- the editing keys go through
            // ProcessKey, so delete and the arrow keys move the caret instead
            // of inserting anything
            match event.logical_key {
                Key::Named(NamedKey::Delete) => {
                    dialog.delete_forward();
                    return true;
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    dialog.move_cursor(-1);
                    return true;
                }
                Key::Named(NamedKey::ArrowRight) => {
                    dialog.move_cursor(1);
                    return true;
                }
                _ => {}
            }
            let rename_mode = dialog.rename_mode;
            match dialog.key_down(code) {
                pvz_ui::user_dialog::NameAnswer::Accepted(name) => {
                    self.finish_new_user_dialog(rename_mode, &name)
                }
                // ref: LawnApp.cpp:789-804 -- a cancel on a first run keeps the
                // box (and raises the name warning); once a profile exists the
                // box just closes
                pvz_ui::user_dialog::NameAnswer::Cancelled => {
                    self.cancel_new_user_dialog(rename_mode);
                }
                pvz_ui::user_dialog::NameAnswer::Pending => {}
            }
            return true;
        }
        if self.scene.user_dialog.is_some() {
            if code == 0x1B {
                self.scene.user_dialog = None;
            }
            return true;
        }
        false
    }

    /// The keys the scene itself handles. // ref: GameSelector::KeyDown (969-1049)
    fn scene_key(&mut self, event: &winit::event::KeyEvent) {
        use winit::keyboard::{Key, NamedKey};
        let key = &event.logical_key;
        match self.scene.scene {
            // ref: TitleScreen::KeyDown (TitleScreen.cpp:540-552) -- a key with
            // loading done starts the game (SOUND_BUTTONCLICK + LoadingCompleted);
            // with the cheat keys + a profile on, the key is remembered for the
            // quick-load ladder.
            pvz_app::scene::Scene::Title => {
                let code = key_code(event);
                // the key may arrive before the first tick syncs the flag
                self.scene.title.cheat_keys_enabled =
                    self.scene.cheat_keys && self.scene.player.is_some();
                let action = self.scene.title.key_down(code);
                if action == pvz_ui::title::TitleAction::Start {
                    self.audio.play("SOUND_BUTTONCLICK");
                    pvz_app::scene::apply_exit(
                        &mut self.scene,
                        pvz_app::scene::SceneExit::TitleDone,
                        &mut Vec::new(),
                    );
                }
            }
            pvz_app::scene::Scene::Selector => {
                if matches!(key, Key::Named(NamedKey::Escape)) {
                    // ref: 971-975 -- escape asks before quitting
                    self.scene.open_quit_confirm();
                }
            }
            // ref: CutScene::KeyDown (1671-1714) -- space/return advance Dave's
            // box; with cheat keys any of space/return/escape cancels the intro
            pvz_app::scene::Scene::LevelIntro => {
                // ref: CutScene::IsShowingCrazyDave (1367-1371) -- the check is
                // time-based, not the message index (Advance returns early when
                // no line is pending, and the cheat cancel then does not fire)
                let showing_dave = self
                    .scene
                    .cutscene
                    .as_ref()
                    .is_some_and(|cutscene| cutscene.is_showing_crazy_dave());
                let advance_dave = matches!(
                    key,
                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space)
                ) && showing_dave;
                if advance_dave {
                    let strings = self.assets.strings();
                    self.scene.advance_dave_dialog(strings);
                } else if self.scene.cheat_keys
                    && matches!(
                        key,
                        Key::Named(NamedKey::Enter)
                            | Key::Named(NamedKey::Space)
                            | Key::Named(NamedKey::Escape)
                    )
                {
                    let strings = self.assets.strings();
                    self.scene.cancel_intro(Some(strings));
                }
            }
            pvz_app::scene::Scene::Playing => {
                // ref: Board::KeyDown (7638-7643) -- Enter/Space advances the
                // vase-breaker stage-clear dialogue while Dave is talking.
                if matches!(key, Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space))
                    && self.scene.scary_potter_dave_talking()
                    && self.scene.crazy_dave.message_index != -1
                {
                    let strings = self.assets.strings();
                    self.scene.advance_scary_potter_dave(strings);
                    return;
                }
                if !self.scene.zen_active() {
                    return;
                }
                match key {
                    // ref: Board::KeyDown 7638-7647 -- Enter/Space advances
                    // Dave's zen tutorial script
                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space) => {
                        let strings = self.assets.strings();
                        self.scene.zen_advance_dave(strings);
                    }
                    // ref: Board::KeyDown 7654-7659 -- Escape drops the cursor
                    Key::Named(NamedKey::Escape) => {
                        let _ = self.scene.cancel_cursor();
                    }
                    _ => {}
                }
            }
            // the challenge screen keeps its own key table (it also handles
            // the limbo five-click); every other overlay goes through
            // `overlay_key`
            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Challenge) => {
                let code = match key {
                    Key::Named(NamedKey::Escape) => 0x1B,
                    _ => return,
                };
                let action = self
                    .scene
                    .challenge
                    .as_mut()
                    .map(|screen| screen.key_down(code))
                    .unwrap_or(pvz_ui::challenge_screen::ChallengeAction::None);
                if action == pvz_ui::challenge_screen::ChallengeAction::BackToMenu {
                    self.scene.challenge = None;
                    self.scene.close_overlay();
                }
            }
            pvz_app::scene::Scene::Overlay(_) => {
                self.overlay_key(key);
            }
            // ref: AwardScreen::KeyDown (452-472) -- the level note answers the
            // same three keys as the help note
            pvz_app::scene::Scene::Award => {
                let award_key = match key {
                    Key::Named(NamedKey::Space) => Some(pvz_ui::award::AwardKey::Space),
                    Key::Named(NamedKey::Enter) => Some(pvz_ui::award::AwardKey::Enter),
                    Key::Named(NamedKey::Escape) => Some(pvz_ui::award::AwardKey::Escape),
                    _ => None,
                };
                if let Some(award_key) = award_key {
                    let action = self
                        .scene
                        .award
                        .as_ref()
                        .map(|screen| screen.key_down(award_key))
                        .unwrap_or(pvz_ui::award::AwardAction::Start);
                    self.finish_level_award(action);
                }
            }
            // ref: CutScene has no key handler while SCENE_ZOMBIES_WON; only a
            // mouse click reaches ZombieWonClick (Board.cpp:4396-4400)
            _ => {}
        }
    }

    /// The keys one of the non-challenge overlays answers.
    ///
    /// // ref: AlmanacDialog.cpp:670-682, StoreScreen.cpp:865-880,
    /// AchievementsScreen.cpp:176-189 (and the option dialog's OK/Back).
    fn overlay_key(&mut self, key: &winit::keyboard::Key) {
        use pvz_app::scene::{OverlayKind, Scene};
        use winit::keyboard::{Key, NamedKey};
        let escape = matches!(key, Key::Named(NamedKey::Escape));
        match self.scene.scene {
            // ref: Dialog::KeyDown -- ESC answers NO, which kills the box
            Scene::Overlay(OverlayKind::Imitater) => {
                if escape {
                    self.scene.imitater_key(0x1B);
                }
            }
            Scene::Overlay(OverlayKind::Almanac { .. }) => {
                if !escape {
                    return;
                }
                let Some(mut dialog) = self.scene.almanac.take() else {
                    return;
                };
                let result = dialog.key_down(0x1B);
                self.scene.almanac = Some(dialog);
                // ref: 670-682 -- ESC leaves the index page to the selector and
                // a sub-page back to the index
                if result == pvz_ui::almanac::AlmanacMouseUp::Close {
                    self.assets.clear_almanac_reanims();
                    self.scene.almanac = None;
                    if self.scene.almanac_returns_to_options {
                        self.scene.almanac_returns_to_options = false;
                        self.scene.scene =
                            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Options);
                        self.scene.scene_age = 0;
                    } else {
                        self.scene.close_overlay();
                    }
                } else {
                    // a sub-page went back to the index: SetPage rebuilt the showcase
                    self.assets.clear_almanac_reanims();
                }
            }
            Scene::Overlay(OverlayKind::Store) => {
                let Some(mut screen) = self.scene.store.take() else {
                    return;
                };
                let code = match key {
                    Key::Named(NamedKey::Escape) => 0x1B,
                    Key::Named(NamedKey::Space) => 0x20,
                    Key::Named(NamedKey::Enter) => 0x0D,
                    _ => {
                        self.scene.store = Some(screen);
                        return;
                    }
                };
                let voice = self.store_voice_playing();
                let (result, effects) = {
                    let strings = self.assets.strings();
                    let mut host = StoreAppHost {
                        session: &mut self.scene,
                        strings,
                        effects: StoreEffects::default(),
                        dave_voice_playing: voice,
                    };
                    screen.key_down_host(&mut host, code);
                    (screen.result, host.effects)
                };
                self.scene.store = Some(screen);
                self.apply_store_effects(effects);
                self.sync_store_dialog();
                self.handle_store_result(result);
            }
            Scene::Overlay(OverlayKind::Achievements) => {
                // ref: 176-189 -- up/down scroll, escape leaves
                let list_key = match key {
                    Key::Named(NamedKey::Escape) => pvz_ui::achievements::ListKey::Escape,
                    Key::Named(NamedKey::ArrowUp) => pvz_ui::achievements::ListKey::Up,
                    Key::Named(NamedKey::ArrowDown) => pvz_ui::achievements::ListKey::Down,
                    _ => return,
                };
                let action = self
                    .scene
                    .achievements
                    .as_mut()
                    .map(|list| list.key_down(list_key))
                    .unwrap_or(pvz_ui::achievements::ListAction::None);
                if action == pvz_ui::achievements::ListAction::Back {
                    self.scene.achievements = None;
                    self.scene.close_overlay();
                }
            }
            // ref: NewOptionsDialog has no key handler of its own; the dialog
            // base answers ESC with the OK button
            Scene::Overlay(OverlayKind::Options) if escape => self.scene.close_overlay(),
            // ref: ZombatarWidget::KeyDown (1521-1539) -- escape backs out one
            // level at a time: confirm sheet -> create sheet -> selector
            Scene::Overlay(OverlayKind::Zombatar) if escape => {
                let action = self
                    .scene
                    .zombatar
                    .as_mut()
                    .map(|screen| screen.escape())
                    .unwrap_or(pvz_ui::zombatar_screen::ZombatarClick::None);
                if action == pvz_ui::zombatar_screen::ZombatarClick::Close {
                    self.scene.zombatar = None;
                    self.scene.close_overlay();
                }
            }
            // ref: AwardScreen.cpp:452-472 -- space/return press the start
            // button, escape takes the menu plate when it is live. On the help
            // note both paths end at the selector (StartButtonPressed 484-488
            // and MouseUp 591-595)
            Scene::Overlay(OverlayKind::Help) => {
                let award_key = match key {
                    Key::Named(NamedKey::Space) => Some(pvz_ui::award::AwardKey::Space),
                    Key::Named(NamedKey::Enter) => Some(pvz_ui::award::AwardKey::Enter),
                    Key::Named(NamedKey::Escape) => Some(pvz_ui::award::AwardKey::Escape),
                    _ => None,
                };
                if let Some(award_key) = award_key {
                    let action = self
                        .scene
                        .award
                        .as_ref()
                        .map(|screen| screen.key_down(award_key))
                        .unwrap_or(pvz_ui::award::AwardAction::Start);
                    self.finish_award(action);
                }
            }
            _ => {}
        }
    }

    /// A release on the zombatar editor.
    ///
    /// The hit rects and the state machine both live in `pvz_ui::zombatar_screen`
    /// (`visible_buttons` / `hit_test_button` / `click`), so this only applies
    /// the two actions that need the session: writing the accepted head to the
    /// profile and leaving the overlay.
    /// // ref: ZombatarWidget::MouseUp (1393-1427) + ButtonDepress (1433-1519)
    fn zombatar_release(&mut self, mx: i32, my: i32) {
        use pvz_ui::zombatar_screen::ZombatarClick;
        let Some(mut screen) = self.scene.zombatar.take() else {
            return;
        };
        let heads = self
            .scene
            .player
            .as_ref()
            .map(|p| p.zombatar_data.clone())
            .unwrap_or_default();
        let head_count = pvz_core::zombatar::ZombatarHeads { data: heads }.head_count() as i32;
        let action = screen.click(head_count, mx, my);
        self.scene.zombatar = Some(screen);
        match action {
            ZombatarClick::None => {}
            // ref: 1440-1442 -- BackToSelector
            ZombatarClick::Close => {
                self.scene.zombatar = None;
                self.scene.close_overlay();
            }
            // ref: 1462-1466 -- SaveDraft appends the record and the sheet
            // falls back to the saved-head list
            ZombatarClick::Accept => {
                let draft = self.scene.zombatar.as_ref().map(|s| s.draft);
                if let (Some(draft), Some(player)) = (draft, self.scene.player.as_mut()) {
                    let mut heads = pvz_core::zombatar::ZombatarHeads {
                        data: player.zombatar_data.clone(),
                    };
                    if heads.save_draft(&draft).is_some() {
                        player.zombatar_data = heads.data;
                        player.zombatar_accepted = 1;
                    }
                }
                self.scene.persist_player();
                if let Some(screen) = self.scene.zombatar.as_mut() {
                    screen.change_state(pvz_ui::zombatar_screen::ZombatarState::List);
                    screen.current_index = screen.current_index.max(0);
                }
            }
            // ref: 471-475 -- "Zombatar Limit Reached"
            ZombatarClick::MaxHeads => self.scene.open_zombatar_limit(),
            // ref: 1414-1425 -- the delete confirm box
            ZombatarClick::Delete => self.scene.open_zombatar_delete_confirm(),
            ZombatarClick::State | ZombatarClick::Page(_) | ZombatarClick::Draft => {}
        }
    }

    /// A press on the store: the bubble, an item, or one of its three buttons.
    /// // ref: StoreScreen::MouseDown (StoreScreen.cpp:1130-1164)
    fn store_press(&mut self, mx: i32, my: i32) {
        let Some(mut screen) = self.scene.store.take() else {
            return;
        };
        screen.refresh_button_hover(mx, my);
        let hit = screen.button_at(mx, my);
        let voice = self.store_voice_playing();
        let (outcome, effects) = {
            let strings = self.assets.strings();
            let mut host = StoreAppHost {
                session: &mut self.scene,
                strings,
                effects: StoreEffects::default(),
                dave_voice_playing: voice,
            };
            if let Some(id) = hit {
                screen.set_button_down(id, true);
                screen.button_press(&mut host, id);
            }
            let outcome = screen.mouse_down_host(&mut host, mx, my);
            (outcome, host.effects)
        };
        self.scene.store = Some(screen);
        self.apply_store_effects(effects);
        if outcome != pvz_ui::store::MouseDownOutcome::Ignored {
            // ref: 958-960 -- a purchase asks the shell for the confirm box
            self.sync_store_dialog();
        }
    }

    /// A release on the store: the three buttons commit here.
    /// // ref: ButtonDepress (StoreScreen.cpp:832-863)
    fn store_release(&mut self, mx: i32, my: i32) {
        let Some(mut screen) = self.scene.store.take() else {
            return;
        };
        screen.refresh_button_hover(mx, my);
        let hit = screen.button_at(mx, my);
        let voice = self.store_voice_playing();
        let (result, effects) = {
            let strings = self.assets.strings();
            let mut host = StoreAppHost {
                session: &mut self.scene,
                strings,
                effects: StoreEffects::default(),
                dave_voice_playing: voice,
            };
            // ButtonWidget commits on release only when the press was held on it.
            let pressed = hit.filter(|id| match id {
                pvz_ui::store::StoreButtonId::Back => screen.back_button.is_down,
                pvz_ui::store::StoreButtonId::Prev => screen.prev_button.is_down,
                pvz_ui::store::StoreButtonId::Next => screen.next_button.is_down,
            });
            screen.set_button_down(pvz_ui::store::StoreButtonId::Back, false);
            screen.set_button_down(pvz_ui::store::StoreButtonId::Prev, false);
            screen.set_button_down(pvz_ui::store::StoreButtonId::Next, false);
            if let Some(id) = pressed {
                screen.button_depress_host(&mut host, id);
            }
            (screen.result, host.effects)
        };
        self.scene.store = Some(screen);
        self.apply_store_effects(effects);
        self.handle_store_result(result);
    }

    /// Answer one of the store's pending boxes.
    /// // ref: StoreScreen.cpp:958-1036
    fn store_answer(&mut self, accepted: bool) {
        let Some(mut screen) = self.scene.store.take() else {
            return;
        };
        let voice = self.store_voice_playing();
        let (result, effects) = {
            let strings = self.assets.strings();
            let mut host = StoreAppHost {
                session: &mut self.scene,
                strings,
                effects: StoreEffects::default(),
                dave_voice_playing: voice,
            };
            screen.answer_dialog_host(&mut host, accepted);
            (screen.result, host.effects)
        };
        self.scene.store = Some(screen);
        self.apply_store_effects(effects);
        self.sync_store_dialog();
        self.handle_store_result(result);
    }

    /// Act on a store result (the C++ WaitForResult callers).
    fn handle_store_result(&mut self, result: pvz_ui::store::StoreResult) {
        if result != pvz_ui::store::StoreResult::None {
            // ref: StoreScreen::RemovedFromManager (809) -- the store kills
            // Dave and stops his voice when the dialog goes away.
            self.scene.crazy_dave.die();
            for foley in [
                pvz_app::audio::FoleyType::CrazyDaveShort,
                pvz_app::audio::FoleyType::CrazyDaveLong,
                pvz_app::audio::FoleyType::CrazyDaveExtraLong,
                pvz_app::audio::FoleyType::CrazyDaveCrazy,
            ] {
                self.audio.stop_foley(foley);
            }
        }
        match result {
            // ref: 834-835 -- Back closes the store
            pvz_ui::store::StoreResult::BackToMenu => {
                self.scene.store = None;
                let parent = self.scene.store_parent.take();
                if self.scene.award_interlude {
                    // the award's store interlude resumes the adventure
                    self.scene.close_overlay();
                } else if let Some(parent) = parent {
                    self.scene.scene = parent;
                    self.scene.scene_age = 0;
                    if parent == pvz_app::scene::Scene::Playing {
                        // ref: ZenGarden::OpenStore 2383-2395 -- the post-store
                        // steps when the store was opened from the zen garden
                        self.scene.after_zen_store_closed();
                    }
                    if parent == pvz_app::scene::Scene::Selector {
                        self.scene.sync_selector();
                    }
                    if parent == pvz_app::scene::Scene::SeedChoosing {
                        self.audio
                            .make_sure_music_playing(pvz_audio::MusicTune::ChooseYourSeeds);
                    }
                } else {
                    self.scene.close_overlay();
                }
            }
            // ref: 1017-1036 -- the tree-of-wisdom shortcut starts its board
            pvz_ui::store::StoreResult::GoToTreeNow => {
                self.scene.store = None;
                self.scene.store_parent = None;
                // ref: the chooser/award callers kill the board/award screen first
                self.scene.award = None;
                self.scene.award_interlude = false;
                self.scene.game_mode = pvz_core::enums::GameMode::GamemodeTreeOfWisdom;
                self.scene.pre_new_game();
            }
            // ref: 781-785 -- the trial unlock returns to the menu
            pvz_ui::store::StoreResult::PurchasedFullVersion => {
                self.scene.store = None;
                self.scene.store_parent = None;
                // ref: AwardScreen.cpp:531-536 -- KillAwardScreen then the
                // selector, even when the store was an award interlude.
                self.scene.award = None;
                self.scene.award_interlude = false;
                self.scene.scene = pvz_app::scene::Scene::Selector;
                self.scene.scene_age = 0;
                self.scene.sync_selector();
            }
            pvz_ui::store::StoreResult::None => {}
        }
    }

    /// Apply what the store host collected (sounds, cursor, profile write,
    /// achievement, Dave's pending voice).
    fn apply_store_effects(&mut self, effects: StoreEffects) {
        for sound in &effects.sounds {
            let name = match sound {
                pvz_ui::store::StoreSound::ButtonClick => "SOUND_BUTTONCLICK",
                pvz_ui::store::StoreSound::HatchbackClose => "SOUND_HATCHBACK_CLOSE",
                pvz_ui::store::StoreSound::HatchbackOpen => "SOUND_HATCHBACK_OPEN",
                pvz_ui::store::StoreSound::Diamond => "SOUND_DIAMOND",
            };
            self.audio.play(name);
        }
        if effects.stop_dave_voice {
            for foley in [
                pvz_app::audio::FoleyType::CrazyDaveShort,
                pvz_app::audio::FoleyType::CrazyDaveLong,
                pvz_app::audio::FoleyType::CrazyDaveExtraLong,
                pvz_app::audio::FoleyType::CrazyDaveCrazy,
            ] {
                self.audio.stop_foley(foley);
            }
        }
        if let Some(hand) = effects.cursor_hand {
            if let Some(window) = self.window.as_ref() {
                window.set_cursor(if hand {
                    winit::window::CursorIcon::Pointer
                } else {
                    winit::window::CursorIcon::Default
                });
            }
        }
        if effects.write_user {
            self.scene.persist_player();
            self.persist_current_user();
        }
        if effects.morticulturalist {
            if let Some(player) = self.scene.player.as_mut() {
                let id = pvz_ui::achievements::achievement_id::MORTICULTURALIST;
                pvz_ui::achievements::give_achievement(&mut player.earned_achievements, id);
            }
        }
        self.flush_dave_foley();
    }

    fn store_voice_playing(&self) -> bool {
        self.audio
            .is_foley_playing(pvz_app::audio::FoleyType::CrazyDaveShort)
            || self
                .audio
                .is_foley_playing(pvz_app::audio::FoleyType::CrazyDaveLong)
            || self
                .audio
                .is_foley_playing(pvz_app::audio::FoleyType::CrazyDaveExtraLong)
    }

    /// Play Dave's queued voice line once (CrazyDaveTalkMessage's PlayFoley).
    fn flush_dave_foley(&mut self) {
        use pvz_ui::crazy_dave::DaveFoley;
        let foley = std::mem::replace(
            &mut self.scene.crazy_dave.pending_foley,
            DaveFoley::None,
        );
        let name = match foley {
            DaveFoley::None => return,
            DaveFoley::Short => "FOLEY_CRAZY_DAVE_SHORT",
            DaveFoley::Long => "FOLEY_CRAZY_DAVE_LONG",
            DaveFoley::ExtraLong => "FOLEY_CRAZY_DAVE_EXTRA_LONG",
            DaveFoley::Crazy => "FOLEY_CRAZY_DAVE_CRAZY",
            DaveFoley::Scream => "FOLEY_CRAZY_DAVE_SCREAM",
            DaveFoley::Scream2 => "FOLEY_CRAZY_DAVE_SCREAM_2",
        };
        self.audio.play(name);
    }

    /// One tick of StoreScreen::Update (640-791), driven from the shell because
    /// the store reads the string table and drives Dave. This was never called,
    /// so store time stayed 0 and the page could not be interacted with.
    fn tick_store(&mut self) {
        if self.scene.scene
            != pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Store)
        {
            return;
        }
        // ref: 642 -- the store holds Dave's title tune
        self.audio
            .make_sure_music_playing(pvz_audio::MusicTune::TitleCrazyDaveMainTheme);
        // ref: 643 -- mApp->UpdateCrazyDave()
        {
            let pvz_app::scene::AppSession {
                crazy_dave,
                app_rng,
                dave_loop_count,
                ..
            } = &mut self.scene;
            let loop_count = *dave_loop_count;
            let mut rand = |min: i32, max: i32| {
                if max < min {
                    return min;
                }
                min + app_rng.next_bounded((max - min + 1) as u32) as i32
            };
            crazy_dave.update(loop_count, &mut rand);
        }
        self.flush_dave_foley();

        let Some(mut screen) = self.scene.store.take() else {
            return;
        };
        // ref: 645-651 -- the overlay coins keep falling behind the boxes
        {
            let mut board = StoreCoinBoard {
                mode: self.scene.game_mode,
                coins_delta: 0,
                diamonds: 0,
            };
            for coin in screen.coins.iter_mut() {
                if coin.dead {
                    continue;
                }
                let _ = coin.update(&mut board, true);
            }
            // Advance the coin reanimations too (the diamond the magic taco
            // drops is a whole-definition reanimation).
            for coin in screen.coins.iter() {
                if coin.dead
                    || pvz_ui::entity_draw::coin_visual(coin)
                        != pvz_ui::entity_draw::CoinVisual::Reanim
                {
                    continue;
                }
                let path = pvz_core::reanim_defs::coin_reanim(coin.coin_type);
                if let Some(path) = pvz_core::reanim_defs::reanim_file(path) {
                    if let Some(reanim) = self.assets.reanim_whole(path) {
                        reanim.update();
                    }
                }
            }
            screen.coins.retain(|coin| !coin.dead);
            if let Some(player) = self.scene.player.as_mut() {
                player.coins = (player.coins + board.coins_delta).clamp(0, 99_999);
            }
        }
        let pointer = self.scene.pointer;
        screen.refresh_button_hover(pointer.0, pointer.1);
        let voice = self.store_voice_playing();
        let effects = {
            let strings = self.assets.strings();
            let mut host = StoreAppHost {
                session: &mut self.scene,
                strings,
                effects: StoreEffects::default(),
                dave_voice_playing: voice,
            };
            screen.update_host(&mut host);
            host.effects
        };
        let result = screen.result;
        self.scene.store = Some(screen);
        self.apply_store_effects(effects);
        self.sync_store_dialog();
        self.handle_store_result(result);
    }

    /// Mirror the store's pending box onto the scene's modal dialog.
    /// // ref: the `WaitForResult` boxes at StoreScreen.cpp:936-1036
    fn sync_store_dialog(&mut self) {
        let Some(screen) = self.scene.store.as_ref() else {
            return;
        };
        let Some(pending) = screen.pending_dialog else {
            return;
        };
        // an existing box for the same step stays put
        if let Some(modal) = self.scene.dialog.as_ref() {
            if modal.store_step == Some(pending) {
                return;
            }
        }
        let (header, body, footer, mode, labels) = match pending {
            pvz_ui::store::PendingStoreDialog::NotEnoughMoney => (
                "[NOT_ENOUGH_MONEY]".to_string(),
                "[CANNOT_AFFORD_ITEM]".to_string(),
                "[DIALOG_BUTTON_OK]".to_string(),
                pvz_ui::dialog::ButtonMode::Footer,
                None,
            ),
            pvz_ui::store::PendingStoreDialog::PurchaseConfirm { .. } => (
                "[BUY_ITEM_HEADER]".to_string(),
                "[BUY_ITEM]".to_string(),
                "".to_string(),
                pvz_ui::dialog::ButtonMode::YesNo,
                Some((
                    "[DIALOG_BUTTON_YES]".to_string(),
                    Some("[DIALOG_BUTTON_NO]".to_string()),
                )),
            ),
            pvz_ui::store::PendingStoreDialog::Upgraded { new_slots } => {
                let body = self
                    .assets
                    .strings()
                    .translate("[NOW_YOU_CAN_CHOOSE_X_SEEDS]")
                    .replace("%d", &new_slots.to_string());
                (
                    "[MORE_SLOTS]".to_string(),
                    body,
                    "[DIALOG_BUTTON_OK]".to_string(),
                    pvz_ui::dialog::ButtonMode::Footer,
                    None,
                )
            }
            pvz_ui::store::PendingStoreDialog::VisitTree => (
                "[VISIT_TREE_HEADER]".to_string(),
                "[VISIT_TREE_BODY]".to_string(),
                "".to_string(),
                pvz_ui::dialog::ButtonMode::YesNo,
                Some((
                    "[DIALOG_BUTTON_YES]".to_string(),
                    Some("[DIALOG_BUTTON_NO]".to_string()),
                )),
            ),
            pvz_ui::store::PendingStoreDialog::FullVersionOnly => (
                "[GET_FULL_VERSION_TITLE]".to_string(),
                "[FULL_VERSION_TO_BUY]".to_string(),
                "[DIALOG_BUTTON_OK]".to_string(),
                pvz_ui::dialog::ButtonMode::Footer,
                None,
            ),
            pvz_ui::store::PendingStoreDialog::BuyPvz => (
                "[BUY_PVZ_TITLE]".to_string(),
                "[BUY_PVZ_BODY]".to_string(),
                "".to_string(),
                pvz_ui::dialog::ButtonMode::YesNo,
                Some((
                    "[GET_FULL_VERSION_YES_BUTTON]".to_string(),
                    Some("[GET_FULL_VERSION_NO_BUTTON]".to_string()),
                )),
            ),
        };
        let mut dialog = pvz_ui::dialog::LawnDialog::new(
            pvz_app::scene::MESSAGE_DIALOG_ID,
            header,
            body,
            footer,
            mode,
        );
        dialog.button_labels = labels;
        dialog.layout(&pvz_ui::dialog::RoughFonts, (0, 0), (400, 300));
        self.scene.dialog = Some(pvz_app::scene::ModalDialog {
            dialog,
            on_yes: pvz_app::scene::DialogIntent::StoreAnswer { accepted: true },
            on_no: pvz_app::scene::DialogIntent::StoreAnswer { accepted: false },
            store_step: Some(pending),
        });
    }

    /// The options layout for the current session.
    ///
    /// // ref: `NewOptionsDialog::NewOptionsDialog` (NewOptionsDialog.cpp:80-111)
    /// -- which stone buttons show depends on the opener (selector, in-game
    /// menu or the seed chooser), the mode (zen garden / tree of wisdom) and
    /// whether the intro is running. `AppSession::options_layout` owns the rule.
    fn options_layout(&self) -> pvz_ui::options_draw::OptionsLayout {
        self.scene.options_layout()
    }

    /// A press on one of the non-challenge overlays.
    ///
    /// // ref: the MouseDown of each screen: AlmanacDialog.cpp:647-668,
    /// StoreScreen.cpp:1130-1164, NewOptionsDialog's widgets, AwardScreen.cpp:
    /// 575-581 and AchievementsScreen.cpp:191-198.
    fn overlay_press(&mut self, mx: i32, my: i32) {
        match self.scene.scene {
            // ref: ImitaterDialog::MouseDown (164-186) -- a press on a card
            // picks the mimic outright (there is no OK button)
            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Imitater) => {
                self.scene.imitater_press(mx, my);
            }
            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Almanac { .. }) => {
                let Some(mut dialog) = self.scene.almanac.take() else {
                    return;
                };
                let result = dialog.mouse_down(&self.scene, mx, my);
                self.scene.almanac = Some(dialog);
                // ref: AlmanacDialog.cpp:649-667 -- the button taps, then the
                // tap for a newly selected thumbnail; the selection also
                // respawns the showcase entity (SetupPlant/SetupZombie)
                match result {
                    pvz_ui::almanac::AlmanacMouseDown::SoundTap => {
                        self.audio.play("SOUND_TAP");
                    }
                    pvz_ui::almanac::AlmanacMouseDown::SoundGraveButton => {
                        self.audio.play("SOUND_GRAVEBUTTON");
                    }
                    pvz_ui::almanac::AlmanacMouseDown::PlantSelected(_)
                    | pvz_ui::almanac::AlmanacMouseDown::ZombieSelected(_) => {
                        self.audio.play("SOUND_TAP");
                        self.assets.clear_almanac_reanims();
                    }
                    pvz_ui::almanac::AlmanacMouseDown::Ignored => {}
                }
            }
            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Store) => {
                self.store_press(mx, my);
            }
            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Achievements) => {
                // ref: AchievementsScreen.cpp:191-198 -- the press only marks
                // the widget; the release routes
                if let Some(list) = self.scene.achievements.as_mut() {
                    list.pressed_more = false;
                }
            }
            _ => {}
        }
    }

    /// A release on one of the non-challenge overlays.
    fn overlay_release(&mut self, mx: i32, my: i32) {
        use pvz_app::scene::{OverlayKind, Scene};
        match self.scene.scene {
            Scene::Overlay(OverlayKind::Almanac { .. }) => {
                let Some(mut dialog) = self.scene.almanac.take() else {
                    return;
                };
                let old_page = dialog.open_page;
                let result = dialog.mouse_up(mx, my);
                let page_changed = dialog.open_page != old_page;
                self.scene.almanac = Some(dialog);
                // a page switch rebuilds the showcase entity (SetPage)
                if page_changed {
                    self.assets.clear_almanac_reanims();
                }
                // ref: AlmanacDialog.cpp:643/675 -- the close button kills the
                // dialog. It normally returns to the selector, but the in-game
                // menu opens it *over* the options box (NewOptionsDialog.cpp:
                // 311-316), so that route goes back to the panel.
                if result == pvz_ui::almanac::AlmanacMouseUp::Close {
                    self.scene.almanac = None;
                    self.assets.clear_almanac_reanims();
                    if self.scene.almanac_returns_to_options {
                        self.scene.almanac_returns_to_options = false;
                        self.scene.scene =
                            pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Options);
                        self.scene.scene_age = 0;
                    } else {
                        self.scene.close_overlay();
                    }
                }
            }
            Scene::Overlay(OverlayKind::Store) => {
                self.store_release(mx, my);
            }
            Scene::Overlay(OverlayKind::Options) => self.options_release(mx, my),
            Scene::Overlay(OverlayKind::Achievements) => {
                let action = self
                    .scene
                    .achievements
                    .as_mut()
                    .map(|list| list.mouse_up(mx, my))
                    .unwrap_or(pvz_ui::achievements::ListAction::None);
                // ref: AchievementsScreen.cpp:199-211 + SlideTo(0, 0)
                if action == pvz_ui::achievements::ListAction::Back {
                    self.scene.achievements = None;
                    self.scene.close_overlay();
                }
            }
            Scene::Overlay(OverlayKind::Help) => {
                // ref: AwardScreen.cpp:583-597 -- a release on one of the three
                // buttons acts; the help note's [MAIN_MENU_BUTTON] returns to
                // the selector (484-488)
                let action = self
                    .scene
                    .award
                    .as_ref()
                    .map(|screen| screen.mouse_up(mx, my))
                    .unwrap_or(pvz_ui::award::AwardAction::None);
                self.finish_award(action);
            }
            Scene::Overlay(OverlayKind::Zombatar) => {
                self.zombatar_release(mx, my);
            }
            Scene::Overlay(OverlayKind::ZenGarden) => {
                self.scene.close_overlay();
            }
            _ => {}
        }
    }

    /// Apply what a press/release on the award screen asked for.
    ///
    /// // ref: `AwardScreen::StartButtonPressed` (474-573) and `MouseUp`
    /// (583-597). The port only ever raises the help note, and both of its
    /// exits (the [MAIN_MENU_BUTTON] and the hidden menu plate's ESC fallback)
    /// kill the screen and return to the selector.
    fn finish_award(&mut self, action: pvz_ui::award::AwardAction) {
        if action == pvz_ui::award::AwardAction::None {
            return;
        }
        // ref: 484-488 -- `KillAwardScreen(); ShowGameSelector();`
        self.scene.award = None;
        self.scene.mouse_down = false;
        self.scene.close_overlay();
        // ref: 447 -- the hand cursor belongs to the note's buttons; the
        // selector picks its own cursor again
        if let Some(window) = self.window.as_ref() {
            window.set_cursor(winit::window::CursorIcon::Default);
        }
    }

    /// Apply what a press/release on the *level* award screen asked for.
    ///
    /// // ref: `AwardScreen::MouseUp` (583-597) and `StartButtonPressed`
    /// (474-573). The help note and the level note share the widget, but the
    /// level note's start button advances the adventure instead of going back
    /// to the selector.
    fn finish_level_award(&mut self, action: pvz_ui::award::AwardAction) {
        use pvz_ui::award::AwardAction;
        match action {
            AwardAction::None => {}
            // ref: AwardScreen::AchievementsContinuePressed (625-651) -- while
            // the earned reel is up the continue button ends the reel and the
            // note's own buttons come back; it does not leave the screen
            AwardAction::Continue
                if self
                    .scene
                    .award
                    .as_ref()
                    .map(|award| award.showing_achievements)
                    .unwrap_or(false) =>
            {
                if let Some(award) = self.scene.award.as_mut() {
                    award.dismiss_reel();
                }
            }
            // ref: 504-570 -- the start button: the next level
            AwardAction::Start | AwardAction::Continue => {
                pvz_app::scene::apply_exit(
                    &mut self.scene,
                    pvz_app::scene::SceneExit::AwardDone,
                    &mut Vec::new(),
                );
            }
            // ref: 591-595 -- the main-menu plate
            AwardAction::Menu => {
                self.scene.award = None;
                self.scene.mouse_down = false;
                self.scene.close_overlay();
            }
        }
        if let Some(window) = self.window.as_ref() {
            window.set_cursor(winit::window::CursorIcon::Default);
        }
    }

    /// A release on the options panel: the two sliders, the two checkboxes and
    /// the back-to-game button.
    ///
    /// // ref: `Slider::MouseDown/MouseDrag` + `Checkbox::MouseDown`
    /// (NewOptionsDialog.cpp:69-78, 150-157) -- the widgets write straight into
    /// the app's volumes and flags, so the port applies each one to `settings`
    /// and lets the next `persist_settings` write it back.
    fn options_release(&mut self, mx: i32, my: i32) {
        use pvz_ui::options_draw::{hit_test_control, slider_value_at, OptionsControl};
        // the same opener rule the draw path uses: the selector's door opens the
        // tall variant, an in-game menu (the chooser's options button) the plain
        // one // ref: DoNewOptions(theFromGameSelector) (610-618)
        let layout = self.options_layout();
        // ref: 154-156 -- the three stone plates above Back To Game. They are
        // tested before the controls because they overlap the slider column
        // on the in-game variant.
        if let Some(button) = layout.hit_test_stone_button(mx, my) {
            use pvz_ui::options_draw::OptionsButton;
            match button {
                // ref: 311-316 -- `DoAlmanacDialog(SEED_NONE, ZOMBIE_INVALID)`
                OptionsButton::ViewAlmanac => self.scene.view_almanac_from_options(),
                // ref: 342-384 -- ask first, restart on YES
                OptionsButton::RestartLevel => self.scene.open_restart_confirm(),
                // ref: 318-340 -- `DoConfirmBackToMain` when there is progress
                // to lose, otherwise straight back to the selector
                OptionsButton::MainMenu => self.scene.open_back_to_main_confirm(),
            }
            return;
        }
        // ref: 1056-1069 -- the OK button closes the panel
        if layout.back_to_game_rect().contains(mx, my) {
            self.scene.close_overlay();
            return;
        }
        let Some(control) = hit_test_control(&layout, mx, my) else {
            return;
        };
        match control {
            // ref: 69-75 -- the slider writes `GetMusicVolume` / `GetSfxVolume`
            OptionsControl::MusicVolume => {
                self.scene.settings.music_volume = slider_value_at(control, &layout, mx);
            }
            OptionsControl::SfxVolume => {
                self.scene.settings.sfx_volume = slider_value_at(control, &layout, mx);
            }
            // ref: 77-78 -- `Set3DAccelerated(!checked)`
            OptionsControl::HardwareAcceleration => {
                tracing::debug!("3D acceleration toggled (the renderer is always accelerated)");
            }
            // ref: 77 + LawnApp::KillNewOptionsDialog (1062-1064) -- the click
            // toggles the box and `mIsWindowed` is the box's inverse
            // (`wantWindowed = !mFullscreenCheckbox->IsChecked()`), so flipping
            // the flag is the whole update; `apply_window_mode` maps it to the
            // window. The draw side reads the same relation through
            // `fullscreen_checked`.
            OptionsControl::Fullscreen => {
                self.scene.settings.is_windowed = !self.scene.settings.is_windowed;
                self.apply_window_mode();
            }
        }
    }

    /// Apply `settings.is_windowed` to the live window.
    ///
    /// `is_windowed` mirrors the C++'s `mIsWindowed`: true means a normal
    /// window, false means fullscreen. The fullscreen checkbox is checked when
    /// `!is_windowed` (NewOptionsDialog.cpp:77 builds it with
    /// `!theApp->mIsWindowed`), so a checked box must leave the windowed mode,
    /// not enter it.
    /// // ref: `SexyAppBase::SwitchScreenMode` (2342-2386) +
    /// `MakeWindow` (`SDL_WINDOW_FULLSCREEN_DESKTOP` when `!mIsWindowed`)
    fn apply_window_mode(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if self.scene.settings.is_windowed {
            window.set_fullscreen(None);
        } else {
            window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
    }

    /// Keep the overlay screens' hover state in step with the cursor.
    ///
    /// // ref: `WidgetManager::MouseMove` -- every widget updates its `mIsOver`
    /// before the frame draws, which is what gives the buttons their highlight.
    fn overlay_hover(&mut self) {
        use pvz_app::scene::{OverlayKind, Scene};
        let (mx, my) = self.canvas_mouse();
        match self.scene.scene {
            // ref: `ZombatarWidget::MouseMove` (1281-1331) -- the tab, grid and
            // swatch under the cursor light up
            Scene::Overlay(OverlayKind::Zombatar) => {
                if let Some(screen) = self.scene.zombatar.as_mut() {
                    let metrics = screen.metrics;
                    screen.hover_tab = -1;
                    screen.hover_grid_cell = -1;
                    screen.hover_color_cell = -1;
                    if screen.state == pvz_ui::zombatar_screen::ZombatarState::Create {
                        for i in 0..pvz_core::zombatar::NUM_ZOMBATAR_PAGES as i32 {
                            let rect = pvz_ui::zombatar_screen::category_rect(i, &metrics);
                            if contains(rect, mx, my) {
                                screen.hover_tab = i;
                                break;
                            }
                        }
                        let count = screen.visible_items();
                        for i in 0..count {
                            let rect = pvz_ui::zombatar_screen::item_hit_rect(i, &metrics);
                            if contains(rect, mx, my) {
                                screen.hover_grid_cell = i;
                                break;
                            }
                        }
                        if screen.hover_grid_cell < 0 && screen.allows_none() {
                            let rect = pvz_ui::zombatar_screen::item_hit_rect(count, &metrics);
                            if contains(rect, mx, my) {
                                screen.hover_grid_cell = count;
                            }
                        }
                        if screen.allows_colors() {
                            let colors = if screen.page == pvz_core::zombatar::ZombatarPage::Skin {
                                pvz_core::zombatar::SKIN_COLOR_COUNT
                            } else {
                                pvz_core::zombatar::PART_COLOR_COUNT
                            };
                            for i in 0..colors {
                                let rect = pvz_ui::zombatar_screen::color_rect(i, &metrics);
                                if contains(rect, mx, my) {
                                    screen.hover_color_cell = i;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            // ref: `AchievementsWidget::MouseMove` (102-103) -- the delete label
            Scene::Overlay(OverlayKind::Achievements) => {
                if let Some(list) = self.scene.achievements.as_mut() {
                    let rect = list.back_button_rect();
                    list.pressed_more = list.pressed_more && contains(rect, mx, my);
                }
            }
            // ref: AlmanacDialog::Update (236-246) -- the hover state and the
            // hand cursor over a thumbnail, a window or any live button
            Scene::Overlay(OverlayKind::Almanac { .. }) => {
                let Some(mut dialog) = self.scene.almanac.take() else {
                    return;
                };
                let mut hand = false;
                dialog.update(&self.scene, (mx, my), &mut |value| hand = value);
                self.scene.almanac = Some(dialog);
                if let Some(window) = self.window.as_ref() {
                    window.set_cursor(if hand {
                        winit::window::CursorIcon::Pointer
                    } else {
                        winit::window::CursorIcon::Default
                    });
                }
            }
            // ref: `AwardScreen::Update` (444-447) -- the buttons refresh their
            // hover state and the cursor turns into a hand over any live one.
            // The level note and the help note are the same widget.
            Scene::Award | Scene::Overlay(OverlayKind::Help) => {
                let down = self.scene.mouse_down;
                let dialog_open = self.scene.dialog.is_some();
                let mut hand = false;
                if let Some(screen) = self.scene.award.as_mut() {
                    screen.update((mx, my), down, dialog_open);
                    hand = screen.wants_hand_cursor();
                }
                if let Some(window) = self.window.as_ref() {
                    window.set_cursor(if hand {
                        winit::window::CursorIcon::Pointer
                    } else {
                        winit::window::CursorIcon::Default
                    });
                }
            }
            _ => {}
        }
    }

    /// A press while the board is playing.
    ///
    /// // ref: Board::MouseDown (4363-4460) -- the board's own hit tests.
    ///
    /// The pointer is already in board space: only the *backdrop* is drawn at
    /// `-BOARD_OFFSET` (the background art carries 220 px of house to the left
    /// of the lawn), while the entities, the seed bank and the coins all use
    /// their board coordinates as canvas coordinates (see
    /// `draw_board_entities`). Shifting the x by `+BOARD_OFFSET` here made
    /// every click land 220 px to the right, so no seed packet could ever be
    /// picked up and nothing could be planted.
    fn board_press(&mut self, mx: i32, my: i32) {
        // ref: Challenge::MouseDown (1023-1027) -- while the vase-breaker's
        // Dave is on screen a click advances his line and never reaches the
        // board (it runs before Board::MouseDown's menu-button branch).
        if self.scene.scary_potter_dave_talking() && self.scene.crazy_dave.message_index != -1 {
            let strings = self.assets.strings();
            self.scene.advance_scary_potter_dave(strings);
            return;
        }
        // ref: Board.cpp:4376 -- the menu button takes the click before the
        // board does, and only while the board accepts interaction
        if self.scene.menu_button_visible && !self.scene.menu_button_disabled {
            let main_menu = matches!(
                self.scene.game_mode,
                pvz_core::enums::GameMode::GamemodeChallengeZenGarden
                    | pvz_core::enums::GameMode::GamemodeTreeOfWisdom
            );
            if pvz_ui::board_hud::menu_button_hit(mx, my, main_menu) {
                self.scene.menu_button_over = true;
                self.scene.menu_button_down = true;
                return;
            }
        }
        if self.scene.zen_active() {
            // ref: Board::MouseDown 4380-4390 -- the zen shop plate
            if self.scene.store_button_visible && !self.scene.store_button_disabled {
                let rect = self.zen_store_button_rect();
                if rect.contains(mx, my) {
                    self.scene.store_button_over = true;
                    self.scene.store_button_down = true;
                    self.audio.play("SOUND_TAP");
                    return;
                }
            }
            // ref: Board::MouseDown 4363-4495 -> the garden's own clicks
            let shovel = pvz_core::rect::Rect::new(
                self.scene.shovel_button.x,
                self.scene.shovel_button.y,
                self.scene.shovel_button.width,
                self.scene.shovel_button.height,
            );
            self.scene.zen_click(mx, my, 0, shovel);
            return;
        }
        // ref: Board::MouseDown (4128-4140) -- the shovel plate is hit-tested
        // before the packets, and a tool in hand digs instead of planting, so
        // the click goes through the tool-aware entry
        self.board_click(mx, my);
    }

    /// ref: Board::GetShovelButtonRect / Board::Board (210) -- the zen shop
    /// plate sits at (678, 33) and is as wide as IMAGE_ZENSHOPBUTTON, 40 tall.
    fn zen_store_button_rect(&mut self) -> pvz_core::rect::Rect {
        self.assets.ensure_resolved("IMAGE_ZENSHOPBUTTON");
        let width = self
            .assets
            .size_of("IMAGE_ZENSHOPBUTTON")
            .map(|(w, _)| w as i32)
            .unwrap_or(51);
        pvz_core::rect::Rect::new(678, 33, width, 40)
    }

    /// One board click, shovel included: hit test, apply, play the foley.
    /// // ref: Board::MouseDown (4363-4460)
    fn board_click(&mut self, mx: i32, my: i32) {
        let outcome = self.scene.board_click(mx, my);
        if outcome != pvz_core::gameplay::ClickOutcome::Nothing {
            tracing::debug!(?outcome, "board click");
        }
        // ref: Board.cpp:2055 PlayFoley(FOLEY_PLANT) after a plant lands;
        // Board.cpp:8479 SOUND_BUZZER when TakeSunMoney fails.
        match outcome {
            pvz_core::gameplay::ClickOutcome::Planted { .. } => self.audio.play("FOLEY_PLANT"),
            pvz_core::gameplay::ClickOutcome::NotEnoughSun => self.audio.play("SOUND_BUZZER"),
            // the pick-up and dig foleys ride on the board's pending_sounds
            _ => {}
        }
    }

    /// One click during the level intro.
    /// // ref: Board::MouseDown (4401-4404) -> CutScene::MouseDown (1652-1669)
    ///
    /// Dave's voice box takes the click while he is up; otherwise the shovel
    /// tutorial is the only interactive part of the intro.
    fn level_intro_press(&mut self, mx: i32, my: i32) {
        // ref: CutScene::MouseDown (1652-1669) -> AdvanceCrazyDaveDialog, whose
        // first guard is "no line pending", after which Board::MouseDown
        // (4401-4404) still runs. Treating the whole Dave window as a dialog
        // click is what kept the 1-5 shovel tutorial from ever starting.
        let strings = self.assets.strings();
        if let Some(outcome) = self.scene.level_intro_click(mx, my, strings) {
            if matches!(outcome, pvz_core::gameplay::ClickOutcome::Planted { .. }) {
                self.audio.play("FOLEY_PLANT");
            }
        }
    }

    /// A release while the board is playing: the menu button fires here.
    /// // ref: `Board::MouseUp` (4595-4598) + `Board::ButtonDepress` -- the
    /// menu plate opens the in-level options box, which is the route back to
    /// the main menu.
    fn board_release(&mut self, mx: i32, my: i32) {
        if self.scene.zen_active() {
            // ref: Board::MouseUp (4593-4640) -- the shop plate first
            let was_store = self.scene.store_button_down;
            self.scene.store_button_down = false;
            let over_store = self.scene.store_button_visible
                && !self.scene.store_button_disabled
                && self.zen_store_button_rect().contains(mx, my);
            self.scene.store_button_over = over_store;
            if was_store && over_store {
                self.scene.open_zen_store();
                return;
            }
            let was_down = self.scene.menu_button_down;
            self.scene.menu_button_down = false;
            if self.scene.menu_button_visible && !self.scene.menu_button_disabled {
                let inside = pvz_ui::board_hud::menu_button_hit(mx, my, true);
                self.scene.menu_button_over = inside;
                if was_down && inside {
                    self.zen_menu_pressed();
                }
            }
            return;
        }
        let was_down = self.scene.menu_button_down;
        self.scene.menu_button_down = false;
        if !self.scene.menu_button_visible || self.scene.menu_button_disabled {
            return;
        }
        let main_menu = matches!(
            self.scene.game_mode,
            pvz_core::enums::GameMode::GamemodeChallengeZenGarden
                | pvz_core::enums::GameMode::GamemodeTreeOfWisdom
        );
        let inside = pvz_ui::board_hud::menu_button_hit(mx, my, main_menu);
        self.scene.menu_button_over = inside;
        if was_down && inside {
            // ref: Board.cpp:4376 -> LawnApp::DoNewOptions -- the pause menu.
            // The box is modal *over* the board, so Back To Game has to return
            // here rather than to the selector.
            self.scene.options_from_board = true;
            // ref: DoNewOptions -> AddDialog -> ModalOpen (LawnApp.cpp:1100-1106)
            // -> Board::Pause(true) (Board.cpp:4648-4669): the board freezes
            // (mPaused), GamePause + GameMusicPause hold the foley and the
            // background tune where they stopped, ShowCoinBank runs when the
            // player has coins, and the mid-level save is written (4665-4668).
            // Called while the scene is still Playing so NeedSaveGame matches.
            self.scene.pause_board_for_menu();
            self.scene.scene = pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Options);
            self.scene.scene_age = 0;
        }
    }

    /// ref: Board::MouseUp (4601-4614) -- the menu plate in zen mode: a
    /// completed tutorial returns to adventure, otherwise it goes to the menu.
    fn zen_menu_pressed(&mut self) {
        let tutorial_done = self
            .scene
            .board
            .as_ref()
            .map(|b| {
                b.base.tutorial_state == pvz_core::enums::TutorialState::TutorialZenGardenCompleted
            })
            .unwrap_or(false);
        if tutorial_done {
            // ref: LawnApp::FinishZenGardenToturial (3099-3104)
            self.scene.board_result = pvz_core::enums::BoardResult::BoardresultWon;
            self.scene.leave_zen_board();
            self.scene.board = None;
            self.scene.cutscene = None;
            self.scene.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
            self.scene.pre_new_game();
        } else {
            self.scene.back_to_main_confirmed();
        }
    }

    /// A press on the challenge screen.
    /// // ref: ChallengeScreen::MouseDown (749-769)
    fn challenge_press(&mut self, mx: i32, my: i32) {
        let Some(screen) = self.scene.challenge.as_mut() else {
            return;
        };
        // the five-click limbo unlock measures gaps against the app clock
        screen.update_count = self.frame_counter as u32;
        screen.mouse_down(mx, my);
    }

    /// A release on the challenge screen: a tile starts its mode.
    /// // ref: ChallengeScreen::ButtonDepress (644-665)
    fn challenge_release(&mut self, mx: i32, my: i32) {
        // the facts borrow the session's player, so take the screen out while
        // the call runs and put it back afterwards
        let Some(mut screen) = self.scene.challenge.take() else {
            return;
        };
        let action = {
            let facts = self.scene.challenge_facts();
            screen.mouse_up(&facts, mx, my)
        };
        self.scene.challenge = Some(screen);
        match action {
            pvz_ui::challenge_screen::ChallengeAction::None => {}
            pvz_ui::challenge_screen::ChallengeAction::BackToMenu => {
                self.scene.challenge = None;
                self.scene.scene = pvz_app::scene::Scene::Selector;
                self.scene.scene_age = 0;
                self.scene.sync_selector();
            }
            pvz_ui::challenge_screen::ChallengeAction::Play(mode) => {
                // ref: 655-656 -- `PreNewGame(mode, true)`
                self.scene.challenge = None;
                self.scene.game_mode = mode;
                self.scene.level = self.scene.player.as_ref().map(|p| p.level).unwrap_or(1);
                self.scene.pre_new_game();
            }
        }
    }

    /// Keep the modal box's stored geometry on the layout the player sees.
    ///
    /// The box opens before the fonts are decoded and before the `[KEY]`
    /// strings are translated, while the renderer draws a localized copy laid
    /// out with the real fonts. Hit-testing the opening rects left most of the
    /// painted plate dead -- the quit box was 27 px off vertically and the
    /// restart box 47 px horizontally too, so clicking the visible button did
    /// nothing. Every press, release and hover re-syncs first.
    /// // ref: LawnDialog::LawnDialog (47-48) + CalcSize (98-154)
    fn sync_modal_geometry(&mut self) {
        let Some(modal) = self.scene.dialog.as_mut() else {
            return;
        };
        pvz_app::render::sync_dialog_layout(&mut modal.dialog, &self.assets);
    }

    /// The continue box's hit rects on the layout the player sees.
    ///
    /// The box opens before the fonts are decoded and before its labels are
    /// localized, while the renderer draws a localized copy measured with the
    /// real fonts. Without this sync the three plates would be off by the same
    /// 27-47 px the plain message boxes used to be.
    /// // ref: ContinueDialog.cpp:31-56 + LawnDialog::CalcSize (98-154)
    fn sync_continue_geometry(&mut self) {
        let Some(dialog) = self.scene.continue_dialog.as_mut() else {
            return;
        };
        let translate = |text: &str| self.assets.strings().translate(text);
        dialog.localized_relayout(
            &pvz_app::render::CanvasFontMetrics::new(&self.assets),
            &translate,
        );
    }

    /// A press while a modal box (or a user dialog) is up. Returns `true` when
    /// the box swallowed it.
    /// // ref: WidgetManager dispatch -- a modal dialog owns the click
    fn press_modal(&mut self, mx: i32, my: i32) -> bool {
        if self.scene.dialog.is_some() {
            self.sync_modal_geometry();
        }
        if let Some(modal) = self.scene.dialog.as_mut() {
            modal.dialog.mouse_down(mx, my);
            return true;
        }
        // ref: LawnApp::DoContinueDialog (654-660) -- the saved-game box is the
        // next modal down (a restart confirm can sit on top of it)
        if self.scene.continue_dialog.is_some() {
            self.sync_continue_geometry();
        }
        if let Some(dialog) = self.scene.continue_dialog.as_mut() {
            dialog.mouse_down(mx, my);
            return true;
        }
        // ref: WidgetManager::GetWidgetAt -- the frontmost widget takes the
        // click, and the create/rename box is added *after* the picker
        // (LawnApp::DoRenameUserDialog 925-933 leaves DIALOG_USERDIALOG up), so
        // the name box must be offered the press first. With the order the
        // other way round the picker swallowed every press and the rename box
        // could never be clicked at all.
        if let Some(dialog) = self.scene.new_user_dialog.as_mut() {
            // ref: WidgetManager::MouseDown -- the edit field is a widget of its
            // own and takes a press that lands on it (EditWidget::MouseDown
            // parks the caret); otherwise the OK/CANCEL pair sees the press, or
            // the matching release never completes the click
            let width = |text: &str| {
                self.assets
                    .font(pvz_ui::user_dialog::FONT_LIST)
                    .map(|f| f.string_width(text))
                    .unwrap_or_else(|| text.chars().count() as i32 * 8)
            };
            if dialog.edit_click(mx, my, &width) {
                return true;
            }
            dialog.box_dialog.mouse_down(mx, my);
            return true;
        }
        // ref: WidgetManager::MouseDown -- the click count decides whether the
        // list only selects or also accepts (UserDialog.cpp:159-166)
        let clicks = self.click_count(mx, my);
        if let Some(dialog) = self.scene.user_dialog.as_mut() {
            match dialog.mouse_down(mx, my, clicks) {
                // only the list answers a press; the three stone plates are
                // ButtonWidgets and report on release (ButtonWidget.cpp:277-294)
                pvz_ui::user_dialog::UserAction::Create => {
                    self.scene.open_create_user_dialog();
                }
                // ref: UserDialog::ListClicked (159-166) -- a double click
                // accepts straight away, without waiting for a release
                pvz_ui::user_dialog::UserAction::Select => {
                    if let Some(name) = dialog.selected_name().map(str::to_string) {
                        self.scene.switch_user(&name);
                        self.scene.user_dialog = None;
                        self.persist_current_user();
                    }
                }
                _ => {}
            }
            return true;
        }
        false
    }

    /// The click count the widget manager would report: 2 for a second press
    /// within the double-click window and near the same spot, else 1.
    ///
    /// // ref: `WidgetManager::MouseDown(x, y, theClickCount)` -- the C++ gets
    /// the count from the platform layer; the port derives it here because
    /// winit reports raw presses only.
    fn click_count(&mut self, mx: i32, my: i32) -> i32 {
        const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);
        const SLOP: i32 = 4;
        let now = Instant::now();
        let clicks = match self.last_click {
            Some((at, (x, y)))
                if now.duration_since(at) <= DOUBLE_CLICK
                    && (mx - x).abs() <= SLOP
                    && (my - y).abs() <= SLOP =>
            {
                2
            }
            _ => 1,
        };
        // a triple press counts as a fresh single, like the C++ table
        self.last_click = if clicks == 2 {
            None
        } else {
            Some((now, (mx, my)))
        };
        clicks
    }

    /// A release while a modal box is up. Returns `true` when it was consumed.
    fn release_modal(&mut self, mx: i32, my: i32) -> bool {
        // a name box's press only counts once its release lands on the same
        // button, so the release has to be offered even when a message box
        // (the name warning) sits on top of it
        if self.scene.dialog.is_some() {
            self.sync_modal_geometry();
            let result = self
                .scene
                .dialog
                .as_mut()
                .map(|modal| modal.dialog.mouse_up(mx, my))
                .unwrap_or(pvz_ui::dialog::DialogResult::Pending);
            if result != pvz_ui::dialog::DialogResult::Pending {
                let intent = self.scene.resolve_dialog(result);
                if intent == pvz_app::scene::DialogIntent::Quit {
                    self.quit_requested = true;
                }
                if let pvz_app::scene::DialogIntent::StoreAnswer { accepted } = intent {
                    self.store_answer(accepted);
                }
            }
            return true;
        }
        // ref: ContinueDialog::ButtonDepress (155-214) -- continue resumes,
        // the second plate asks for a restart, cancel leaves the level
        if self.scene.continue_dialog.is_some() {
            self.sync_continue_geometry();
            let answer = self
                .scene
                .continue_dialog
                .as_mut()
                .map(|dialog| dialog.mouse_up(mx, my))
                .unwrap_or(pvz_ui::dialog::ContinueAnswer::Pending);
            if answer != pvz_ui::dialog::ContinueAnswer::Pending {
                self.scene.resolve_continue(answer);
            }
            return true;
        }
        // ref: WidgetManager::MouseUp (581-611) -- the release goes to the
        // widget that took the press, so the name box comes first here too
        if let Some(dialog) = self.scene.new_user_dialog.as_mut() {
            let rename_mode = dialog.rename_mode;
            match dialog.mouse_up(mx, my) {
                pvz_ui::user_dialog::NameAnswer::Accepted(name) => {
                    self.finish_new_user_dialog(rename_mode, &name)
                }
                pvz_ui::user_dialog::NameAnswer::Cancelled => {
                    self.cancel_new_user_dialog(rename_mode);
                }
                pvz_ui::user_dialog::NameAnswer::Pending => {}
            }
            return true;
        }
        if let Some(dialog) = self.scene.user_dialog.as_mut() {
            // ref: UserDialog::ButtonDepress (169-186) -- the release answers
            // for the plate that was held, the list only for OK/CANCEL
            let action = dialog.mouse_up(mx, my);
            let name = dialog.selected_name().map(str::to_string);
            match action {
                pvz_ui::user_dialog::UserAction::Rename => {
                    if let Some(name) = name {
                        self.scene.open_rename_user_dialog(&name);
                    }
                }
                pvz_ui::user_dialog::UserAction::Delete => {
                    if let Some(name) = name {
                        self.scene.open_delete_user_confirm(&name);
                    }
                }
                pvz_ui::user_dialog::UserAction::Select => {
                    if let Some(name) = name {
                        self.scene.switch_user(&name);
                        self.persist_current_user();
                    }
                    self.scene.user_dialog = None;
                }
                pvz_ui::user_dialog::UserAction::Cancel => {
                    self.scene.user_dialog = None;
                }
                _ => {}
            }
            return true;
        }
        false
    }

    /// ref: `LawnApp::FinishCreateUserDialog` (769-835) /
    /// `FinishRenameUserDialog` (935-979)
    ///
    /// The C++ branches on `isYes` and on the typed name: an empty name raises
    /// `DIALOG_CREATEUSERERROR`, a duplicate raises the `[NAME_CONFLICT]` box,
    /// and only a fresh, unique name creates the record and makes it current.
    fn finish_new_user_dialog(&mut self, rename_mode: bool, name: &str) {
        // ref: 777-800 -- an empty name on the *create* box keeps it up and
        // explains why. The rename box is silent instead: 951-952 returns
        // without a word when `GetName()` came back empty, so no warning box
        // is raised for it.
        if name.is_empty() {
            if !rename_mode {
                self.scene.open_name_error(false);
            }
            return;
        }
        if rename_mode {
            // ref: 945-952 -- the rename box reads the old name off the picker
            // and returns without closing when it has no target at all; a
            // cancel path with nothing to rename must not fall through to the
            // create branch and add a second record.
            let Some(old) = self.scene.pending_user.clone() else {
                tracing::warn!("the rename box had no target profile");
                self.scene.new_user_dialog = None;
                return;
            };
            self.scene.new_user_dialog = None;
            // ref: 955-966 -- a clash keeps the rename box and warns
            if !self.scene.rename_user(&old, name) {
                self.scene.open_rename_user_dialog(&old);
                self.scene.open_name_conflict(true);
            }
            return;
        }
        self.scene.new_user_dialog = None;
        // ref: LawnApp.cpp:807-823 -- AddProfile, save the list, then make
        // the new record current
        match self.scene.profile_store.as_mut() {
            Some(store) => {
                if store.add_profile(name).is_none() {
                    // ref: 808-819 -- a duplicate name raises the conflict box
                    self.scene.open_create_user_dialog();
                    if let Some(dialog) = self.scene.new_user_dialog.as_mut() {
                        dialog.edit_text = name.to_string();
                    }
                    self.scene.open_name_conflict(false);
                    return;
                }
                self.scene.profiles = store.names();
            }
            None => self.scene.profiles.push(name.to_string()),
        }
        self.scene.switch_user(name);
        // ref: 825-826 -- both boxes close once the profile exists
        self.scene.user_dialog = None;
        self.scene.selector_new_user = false;
        self.scene.persist_player();
        // ref: `RegistryWriteString("CurUser", ...)` (LawnApp.cpp:317) -- the
        // next launch resumes this profile
        self.persist_current_user();
    }

    /// A cancel / escape on the create or rename box.
    ///
    /// // ref: LawnApp.cpp:789-804 -- `mPlayerInfo == nullptr` (a first run) turns
    /// a cancel into the name warning, because the game cannot continue without
    /// a profile; otherwise the box just closes (804). A rename cancel never
    /// raises that warning: `FinishRenameUserDialog` (938-943) only kills the
    /// box and hands the focus back to the picker.
    fn cancel_new_user_dialog(&mut self, rename_mode: bool) {
        if !rename_mode && self.scene.player.is_none() {
            self.scene.open_name_error(false);
            return;
        }
        self.scene.new_user_dialog = None;
        if rename_mode {
            self.scene.pending_user = None;
        }
    }

    /// The last cursor position mapped into the 800x600 game canvas.
    ///
    /// The picture lives in the inset 4:3 viewport, so the surface position is
    /// mapped through [Canvas::surface_to_canvas]: points in the letterbox
    /// bars clamp to the picture edge instead of scaling back into it.
    fn canvas_mouse(&self) -> (i32, i32) {
        let Some(state) = self.window_state.as_ref() else {
            return (0, 0);
        };
        let canvas = pvz_render::Canvas::fit_4_3(state.config.width, state.config.height);
        let (cx, cy) = canvas.surface_to_canvas(self.last_mouse.0 as f32, self.last_mouse.1 as f32);
        (cx as i32, cy as i32)
    }

    /// The click the title/selector/chooser routing understands.
    /// ref: the window_event MouseInput arm
    fn scene_click(&mut self) {
        // Only the title reacts today; the selector and chooser arms arrive with
        // the UI widget batch, so an `if` is the honest shape of the current
        // routing table.
        if self.scene.scene == pvz_app::scene::Scene::Title {
            if let pvz_ui::title::TitleAction::Start = self.scene.title.click() {
                // ref: TitleScreen::MouseDown (531-537) -> PlaySample(SOUND_BUTTONCLICK)
                self.audio.play("SOUND_BUTTONCLICK");
                pvz_app::scene::apply_exit(
                    &mut self.scene,
                    pvz_app::scene::SceneExit::TitleDone,
                    &mut Vec::new(),
                );
            }
        }
    }

    /// ref: 1578-1579 -- the closing record, written once.
    fn record_demo_close(&mut self) {
        self.demo_player = None;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window_state.is_some() {
            return;
        }
        // ref: SexyAppBase::mPreferredX/mPreferredY + mWidth/mHeight — the saved
        // window position wins over the default 800x600 canvas
        // The picture keeps 4:3 through the inset viewport at any window
        // size, so the window itself is freely resizable; 800x600 stays the
        // default so a fresh window opens with the picture filling it.
        let mut attrs = Window::default_attributes()
            .with_title("Plants vs. Zombies")
            .with_resizable(true)
            .with_inner_size(winit::dpi::LogicalSize::new(
                CANVAS_W as f64,
                CANVAS_H as f64,
            ));
        if self.settings.preferred_x >= 0 && self.settings.preferred_y >= 0 {
            attrs = attrs.with_position(winit::dpi::PhysicalPosition::new(
                self.settings.preferred_x,
                self.settings.preferred_y,
            ));
        }
        let window = std::sync::Arc::new(event_loop.create_window(attrs).expect("create window"));

        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        // an Arc<Window> target lets the surface be 'static and the app keep a
        // handle for requesting redraws (winit has no implicit render loop)
        let surface = instance
            .create_surface(window.clone())
            .expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("no suitable GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("pvz-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        }))
        .expect("request device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // ref: SexyAppBase::Init -- the renderer owns the pipelines, the
        // sampler and the vertex buffer; the app only keeps the surface.
        let renderer = pvz_render::Renderer::new(&device, &queue, format);
        self.window = Some(window);
        self.window_state = Some(AppWindow {
            surface,
            device,
            queue,
            config,
            renderer,
        });
        // ref: `SexyAppBase::MakeWindow` (Window.cpp:42-71) -- the saved screen
        // mode is applied to the first window too (`SDL_WINDOW_FULLSCREEN_DESKTOP`
        // when `!mIsWindowed`), not only when the checkbox is clicked.
        self.apply_window_mode();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // ref: the C++ dispatches input to the widget manager before the board
        // update; the logic tick therefore runs before the GPU state is borrowed.
        match event {
            WindowEvent::CloseRequested => {
                // ref: SexyAppBase::PreTerminate — settings then the recording,
                // in that order, before the loop exits for good.
                // ref: LawnApp::ShutdownHook (242-249) -- save the mid-level game
                // while the music is still alive, so a quit mid-level resumes here.
                self.scene.try_to_save_game();
                self.persist_settings();
                let dir = self.data_dir.clone();
                if let Err(err) = self.persist_demo(&dir) {
                    tracing::warn!(%err, "could not save the demo on close");
                }
                event_loop.exit();
            }
            WindowEvent::MouseInput {
                button: winit::event::MouseButton::Left,
                state: winit::event::ElementState::Pressed,
                ..
            } => {
                tracing::debug!(scene = ?self.scene.scene, "mouse press");
                let (mx, my) = self.canvas_mouse();
                // a modal box owns every click while it is up
                if self.press_modal(mx, my) {
                    return;
                }
                // ref: the scene click routing (rewritten) -- the title's start
                // button and the selector's adventure door advance the flow
                match self.scene.scene {
                    pvz_app::scene::Scene::SeedChoosing => {
                        self.scene.chooser_mouse_down(mx, my);
                    }
                    pvz_app::scene::Scene::Title => {
                        if let pvz_ui::title::TitleAction::Start = self.scene.title.click() {
                            // ref: TitleScreen::MouseDown (531-537)
                            self.audio.play("SOUND_BUTTONCLICK");
                            pvz_app::scene::apply_exit(
                                &mut self.scene,
                                pvz_app::scene::SceneExit::TitleDone,
                                &mut Vec::new(),
                            );
                        }
                    }
                    pvz_app::scene::Scene::Selector => {
                        // ref: TrackButton (919-931) -- the static doors ride the
                        // BG_Right track and the wood signs ride their own tracks,
                        // so the probe resolves both (the same call the hover uses)
                        let door = self.selector_door_at(mx, my);
                        tracing::debug!(mx, my, ?door, "selector click");
                        if let Some(door) = door {
                            self.scene.selector_down = Some(door);
                            if door == pvz_ui::selector::SelectorButton::Adventure {
                                // ref: GameSelector::ClickedAdventure (1146-1173) --
                                // the adventure door runs its gates, then starts
                                // the 450-tick countdown: stop the music, disable
                                // every door, raise the zombie hand. The board
                                // does not build until that countdown ends (the
                                // update loop routes it via route_starting_game).
                                let mut events = Vec::new();
                                if pvz_app::scene::selector_adventure_clicked(
                                    &mut self.scene,
                                    &mut events,
                                ) && self.scene.scene == pvz_app::scene::Scene::Selector
                                {
                                    pvz_app::scene::start_selector_countdown(
                                        &mut self.scene,
                                        &mut events,
                                    );
                                    self.assets.spawn_zombie_hand();
                                    // ref: 1164 -- the dirt rises with the hand
                                    events
                                        .push(pvz_app::scene::SceneEvent::Sound("SOUND_DIRT_RISE"));
                                }
                                self.apply_scene_events(&events);
                            } else {
                                let mut events: Vec<pvz_app::scene::SceneEvent> = Vec::new();
                                let _ = pvz_app::scene::selector_button_clicked(
                                    &mut self.scene,
                                    door,
                                    &mut events,
                                );
                                self.apply_scene_events(&events);
                            }
                        }
                    }
                    pvz_app::scene::Scene::Playing => {
                        // ref: Board::MouseDown (4363-4460) -- the board owns
                        // the coin pick-ups, the packet pick-ups and the
                        // plantings while the level runs.
                        self.board_press(mx, my);
                    }
                    // ref: Board::MouseDown (4401-4404) -- during the intro the
                    // board still answers the mouse: Dave's box, then the
                    // shovel tutorial that adventure 1-5 opens with
                    pvz_app::scene::Scene::LevelIntro => {
                        self.level_intro_press(mx, my);
                    }
                    // ref: AwardScreen::MouseDown (575-581) -- only the tap
                    // sound; the action lands on the release
                    pvz_app::scene::Scene::Award => {
                        self.scene.mouse_down = true;
                        self.scene.pointer = (mx, my);
                        if let Some(screen) = self.scene.award.as_mut() {
                            screen.update((mx, my), true, self.scene.dialog.is_some());
                        }
                    }
                    // ref: CutScene::ZombieWonClick (1530-1536) -> LawnApp::EndLevel
                    // (565-581) -- a click once the lost cut scene is over (or at
                    // any time with the cheat keys) restarts the level. Before the
                    // scene ends the click is ignored (the box appears on its own
                    // at LOST_TIME_END).
                    pvz_app::scene::Scene::ZombiesWon => {
                        if pvz_core::cutscene::zombie_won_click(
                            self.scene.zombies_won_time,
                            self.scene.cheat_keys,
                        ) {
                            self.scene.try_again();
                        }
                    }
                    pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Challenge) => {
                        self.challenge_press(mx, my);
                    }
                    // every other overlay answers the mouse itself; the press
                    // is routed in `overlay_press`
                    pvz_app::scene::Scene::Overlay(_) => {
                        // ref: WidgetManager::mDownButtons -- the held button
                        // gives the award screen its pressed frame
                        self.scene.mouse_down = true;
                        self.scene.pointer = (mx, my);
                        self.overlay_press(mx, my);
                    }
                }
            }
            // ref: Board::MouseDownWithPlant (3587-3592) -- the right button
            // puts whatever the cursor holds back (a seed returns to its
            // packet still charged, a tool leaves the hand)
            WindowEvent::MouseInput {
                button: winit::event::MouseButton::Right,
                state: winit::event::ElementState::Pressed,
                ..
            } => {
                if matches!(
                    self.scene.scene,
                    pvz_app::scene::Scene::Playing | pvz_app::scene::Scene::LevelIntro
                ) {
                    let outcome = self.scene.cancel_cursor();
                    tracing::debug!(?outcome, "right click");
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // ref: `AchievementsWidget::MouseWheel` (213-220) -- the wheel
                // re-arms the scroll and picks its direction; every other
                // screen in the M5 flow ignores it
                if self.scene.scene
                    == pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Achievements)
                {
                    let up = match delta {
                        winit::event::MouseScrollDelta::LineDelta(_, y) => y > 0.0,
                        winit::event::MouseScrollDelta::PixelDelta(pos) => pos.y > 0.0,
                    };
                    if let Some(list) = self.scene.achievements.as_mut() {
                        list.scroll_value = pvz_ui::achievements::DEFAULT_SCROLL_VALUE;
                        list.scroll_direction = if up { 1 } else { -1 };
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.last_mouse = (position.x, position.y);
                // ref: WidgetManager::MouseMove -- the hovered widget updates its
                // mIsOver, which is what lights a stone plate's label
                let (mx, my) = self.canvas_mouse();
                if let Some(dialog) = self.scene.user_dialog.as_mut() {
                    dialog.mouse_move(mx, my);
                } else if let Some(dialog) = self.scene.new_user_dialog.as_mut() {
                    dialog.box_dialog.update_mouse(mx, my);
                }
                // ref: WidgetManager::MouseMove -- the modal box's two plates
                // light up on hover; without this they never swapped to the
                // bright-green label
                if self.scene.dialog.is_some() {
                    self.sync_modal_geometry();
                }
                if let Some(modal) = self.scene.dialog.as_mut() {
                    modal.dialog.update_mouse(mx, my);
                }
                // ref: WidgetManager::MouseMove -- the continue box's three
                // plates light up on hover too
                if self.scene.continue_dialog.is_some() {
                    self.sync_continue_geometry();
                }
                if let Some(dialog) = self.scene.continue_dialog.as_mut() {
                    dialog.update_mouse(mx, my);
                }
                // ref: SeedChooserScreen::Update (517-518) -- the widget copies
                // the widget manager's last mouse position every frame, which
                // is what lights the hover state, the hand cursor and the seed
                // tooltips
                if self.scene.scene == pvz_app::scene::Scene::SeedChoosing {
                    self.scene.chooser_mouse_move(mx, my);
                }
                // ref: ImitaterDialog::Update (80-85) -- the box tracks the
                // pointer for its own tooltip and hand cursor
                if self.scene.scene
                    == pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Imitater)
                {
                    pvz_app::scene::imitater_mouse_move(&mut self.scene, mx, my);
                }
                // ref: WidgetManager::MouseMove -- the selector's doors track
                // mIsOver so the wood signs can swap in their pressed art
                if self.scene.scene == pvz_app::scene::Scene::Selector {
                    let (mx, my) = self.canvas_mouse();
                    self.scene.selector_hover = self.selector_door_at(mx, my);
                } else {
                    self.scene.selector_hover = None;
                }
                // ref: TitleScreen.cpp:63 + HyperlinkWidget::Draw (54-57) --
                // mStartButton->mIsOver lights the label orange
                if self.scene.scene == pvz_app::scene::Scene::Title {
                    let (mx, my) = self.canvas_mouse();
                    let over = pvz_ui::widget::rect_contains(self.scene.title.button, mx, my);
                    self.scene.title.set_hover(over);
                } else {
                    self.scene.title.set_hover(false);
                }
                // ref: WidgetManager::mLastMouseX/mLastMouseY -- the award
                // screen's buttons hit-test against the live pointer
                self.scene.pointer = self.canvas_mouse();
                self.overlay_hover();
                // ref: Board::UpdateCursor (Board.cpp:2902-3001) -- the board
                // swaps in the hand over anything clickable
                let (mx, my) = self.canvas_mouse();
                self.update_board_cursor(mx, my);
            }
            WindowEvent::MouseInput {
                button: winit::event::MouseButton::Left,
                state: winit::event::ElementState::Released,
                ..
            } => {
                let (mx, my) = self.canvas_mouse();
                if self.release_modal(mx, my) {
                    return;
                }
                self.scene.selector_down = None;
                self.scene.mouse_down = false;
                if self.scene.scene
                    == pvz_app::scene::Scene::Overlay(pvz_app::scene::OverlayKind::Challenge)
                {
                    self.challenge_release(mx, my);
                    return;
                }
                if self.scene.scene == pvz_app::scene::Scene::Award {
                    let action = self
                        .scene
                        .award
                        .as_ref()
                        .map(|screen| screen.mouse_up(mx, my))
                        .unwrap_or(pvz_ui::award::AwardAction::None);
                    self.finish_level_award(action);
                    return;
                }
                if matches!(self.scene.scene, pvz_app::scene::Scene::Overlay(_)) {
                    self.overlay_release(mx, my);
                    return;
                }
                if self.scene.scene == pvz_app::scene::Scene::SeedChoosing {
                    if self.scene.chooser_mouse_up(mx, my) {
                        // ref: ButtonDepress(Start) -> the bank committed;
                        // CutScene::EndSeedChooser + StartPlaying follow
                        pvz_app::scene::apply_exit(
                            &mut self.scene,
                            pvz_app::scene::SceneExit::SeedsChosen,
                            &mut Vec::new(),
                        );
                    }
                    return;
                }
                if self.scene.scene == pvz_app::scene::Scene::Playing {
                    self.board_release(mx, my);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // ref: WidgetManager::KeyDown -- the focused widget gets the key
                // first; a modal box and the name field both take it whole
                if event.state != winit::event::ElementState::Pressed {
                    return;
                }
                let mouse = self.canvas_mouse();
                if self.debug.key(&event.logical_key, &mut self.scene, mouse) {
                    return;
                }
                if self.key_pressed(&event) {
                    return;
                }
                self.scene_key(&event);
            }
            WindowEvent::Resized(size) => {
                let Some(state) = self.window_state.as_mut() else {
                    return;
                };
                state.config.width = size.width.max(1);
                state.config.height = size.height.max(1);
                state.surface.configure(&state.device, &state.config);
                // re-letterbox immediately: a resize while the loop idles
                // would otherwise keep showing the old projection until the
                // next redraw
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Moved(position) => {
                // ref: mPreferredX/mPreferredY are written back on exit
                self.settings.preferred_x = position.x;
                self.settings.preferred_y = position.y;
            }
            WindowEvent::RedrawRequested => {
                if self.quit_requested {
                    // ref: LawnApp::ButtonDepress(DIALOG_QUIT) -> the app closes
                    self.persist_settings();
                    let dir = self.data_dir.clone();
                    let _ = self.persist_demo(&dir);
                    event_loop.exit();
                    return;
                }
                self.frame_counter += 1;
                // ref: LawnApp::Update -- one 10 ms logic tick per 10 ms of
                // elapsed time, NOT per fixed number of redraws.
                //
                // ref: SexyAppBase::UpdateFTimeAcc (2492-2507) + Process
                // (2698-2704): the C++ accumulates the real elapsed
                // milliseconds and runs one tick per 10 ms it has banked, so
                // the game runs at a fixed 100 Hz whether the display manages
                // 30 fps or 240. The port used to run a tick every 6 redraws,
                // which silently tied the game speed to the frame rate: on a
                // 151 fps display the game ran at 25 Hz, a quarter speed.
                let now = Instant::now();
                // microseconds, not milliseconds: truncating each frame gap to
                // whole milliseconds would drop up to 1 ms per frame, which
                // at 151 fps is 151 ms of game time lost every second
                let elapsed_us = now.duration_since(self.last_tick_time).as_micros() as u64;
                self.last_tick_time = now;
                let ticks = self.clock.advance(elapsed_us);
                self.debug.apply_jump(&mut self.scene);
                for _ in 0..self.debug.ticks(ticks) {
                    self.logic_tick();
                    self.debug.after_tick(&self.scene);
                }

                // ref: LawnApp::Draw -- the active scene assembles one render
                // list; the window shell only uploads and submits it.
                let (surface_w, surface_h) = self
                    .window_state
                    .as_ref()
                    .map(|state| (state.config.width, state.config.height))
                    .unwrap_or((CANVAS_W as u32, CANVAS_H as u32));
                // the picture always keeps 4:3: the canvas insets it into a
                // centred viewport and the GPU pass letterboxes the rest
                let canvas = pvz_render::Canvas::fit_4_3(surface_w, surface_h);
                let list = pvz_app::render::build_frame(&mut self.scene, &mut self.assets, canvas);
                let clear = clear_color_for(self.scene.scene);
                if std::env::var_os("PVZ_TRACE_FRAMES").is_some() && self.frame_counter % 30 == 1 {
                    let board_x = self.scene.board.as_ref().map(|b| b.offset_x).unwrap_or(0);
                    let bank_y = self
                        .scene
                        .board
                        .as_ref()
                        .map(|b| b.seed_bank.y)
                        .unwrap_or(0);
                    let zombies = self
                        .scene
                        .board
                        .as_ref()
                        .map(|b| b.zombies.size())
                        .unwrap_or(0);
                    let ct = self
                        .scene
                        .cutscene
                        .as_ref()
                        .map(|c| c.cutscene_time)
                        .unwrap_or(-1);
                    tracing::debug!(
                        frame = self.frame_counter,
                        ticks = self.clock.tick_count,
                        scene = ?self.scene.scene,
                        cutscene_time = ct,
                        board_x,
                        bank_y,
                        zombies,
                        quads = list.quad_count(),
                        batches = list.batches.len(),
                        "frame"
                    );
                }

                let Some(state) = self.window_state.as_mut() else {
                    return;
                };
                let frame = match state.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f) => f,
                    wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                    // ref: the C++ re-creates the swapchain on
                    // DXGI_ERROR_STATUS_OCCLUDED/out-of-date; the port
                    // reconfigures and asks for the next frame -- without the
                    // request the loop stops drawing after a resize/move
                    // (observed: frames freeze on the first TOPMOST resize)
                    wgpu::CurrentSurfaceTexture::Outdated => {
                        state.surface.configure(&state.device, &state.config);
                        if let Some(window) = &self.window {
                            window.request_redraw();
                        }
                        return;
                    }
                    _ => {
                        state.surface.configure(&state.device, &state.config);
                        return;
                    }
                };
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut enc =
                    state
                        .device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("frame-encoder"),
                        });
                {
                    let mut rpass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("clear+sprites"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(clear),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });

                    // lazy texture upload: a sprite uploads the first time a
                    // finished list references it; a sprite the list marks as
                    // refreshed (the pool caustic texture) re-uploads every frame
                    for index in 0..list.sprites.len() as u32 {
                        let refresh = list.refresh_sprites.contains(&index);
                        if state.renderer.has_texture(index) && !refresh {
                            continue;
                        }
                        let Some(texture) = self.assets.texture(index) else {
                            continue;
                        };
                        let repeat = list
                            .sprites
                            .get(index as usize)
                            .map(|sprite| sprite.repeat)
                            .unwrap_or(false);
                        state.renderer.upload_texture_with_repeat(
                            &state.device,
                            &state.queue,
                            index,
                            texture.width,
                            texture.height,
                            &texture.rgba,
                            repeat,
                        );
                    }
                    state
                        .renderer
                        .draw(&state.device, &state.queue, &mut rpass, &list);
                }
                state.queue.submit([enc.finish()]);
                state.queue.present(frame);

                // the next frame is chained from here, not only from
                // about_to_wait: after a surface reconfigure (resize/move/
                // TOPMOST) winit can drop the pending redraw and the loop would
                // freeze on the last frame -- the C++ runs its own continuous
                // UpdateFrames loop, the port chains the equivalent here
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }

    /// winit only redraws on demand, so the loop has to ask for the next frame.
    ///
    /// ref: SexyAppBase::UpdateFrames -- the C++ app runs a continuous frame
    /// loop; the port gets the same behaviour by requesting a redraw once the
    /// previous one finished.
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Half-open point test for a `(x, y, w, h)` rect.
fn contains(rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= rect.0 && y >= rect.1 && x < rect.0 + rect.2 && y < rect.1 + rect.3
}

/// The key as the C++ `KeyCode` the dialogs compare against.
/// // ref: `misc/KeyCodes.h` -- escape 0x1B, return 0x0D, space 0x20
fn key_code(event: &winit::event::KeyEvent) -> u32 {
    use winit::keyboard::{Key, NamedKey};
    match &event.logical_key {
        Key::Named(NamedKey::Escape) => 0x1B,
        Key::Named(NamedKey::Enter) => 0x0D,
        Key::Named(NamedKey::Space) => 0x20,
        Key::Named(NamedKey::Backspace) => 0x08,
        Key::Character(chars) => chars.chars().next().map(|c| c as u32).unwrap_or(0),
        _ => 0,
    }
}

/// The clear colour behind the 4:3 picture: pure black, so the letterbox
/// bars read as bars at every window size.
fn clear_color_for(_scene: pvz_app::scene::Scene) -> wgpu::Color {
    wgpu::Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    // ref: SexyAppBase::DoParseCmdLine (3202-3242) -- an unknown switch is fatal.
    let options = pvz_app::cli::parse_args(std::env::args().skip(1))
        .map_err(|err| anyhow::anyhow!(err.to_string()))?;

    // ref: SexyAppBase::Init (3364-3370) -- the resource folder locates
    // main.pak and properties/. -resdir wins, then the executable's folder.
    // A bare .pak switch overrides just the file.
    let res_dir = pvz_app::paths::resource_dir(options.resource_dir.as_deref());
    let pak = options
        .pak
        .clone()
        .or_else(|| pvz_app::paths::find_pak(&res_dir));
    if let Some(p) = &pak {
        tracing::info!(pak = %p.display(), resdir = %res_dir.display(), "using pak");
    } else {
        tracing::warn!(
            resdir = %res_dir.display(),
            "no main.pak found; window will stay on the clear color"
        );
    }

    // ref: LawnApp::LawnApp (1643-1646) -- default.xml, Layout.xml, then the
    // pvz-portable.xml override, all merged in that order.
    let mut pak_reader = pak.as_ref().and_then(|path| {
        let mut interface = pvz_asset::PakInterface::new();
        interface.add_pak_file(path).ok().map(|_| interface)
    });
    let properties = pvz_app::paths::load_properties(&res_dir, pak_reader.as_mut());
    tracing::info!(
        strings = properties.strings.len(),
        integers = properties.integers.len(),
        "properties loaded"
    );
    // ref: TitleScreen::TitleScreen (TitleScreen.cpp:55) -- the title reads
    // mDisplayPartnerLogo from GetBoolean("DisplayPartnerLogo", false), i.e.
    // properties/partner.xml merged under the language files.
    let display_partner_logo = properties.get_boolean("DisplayPartnerLogo", false);

    // ref: SexyAppBase::ReadFromRegistry (1319-1360) -- the settings load before
    // the window exists so the saved size/position/vsync apply immediately.
    let data_dir = pvz_app::paths::app_data_dir(options.save_dir.as_deref());
    // The C++ only enables persistence when the properties define RegistryKey;
    // this port defaults it on (see pvz_app::paths' module docs).
    let registry_key = if std::env::var_os("PVZ_DISABLE_SETTINGS").is_some() {
        String::new()
    } else {
        pvz_app::paths::DEFAULT_REGISTRY_KEY.to_string()
    };
    let settings = pvz_app::paths::load_settings(&data_dir, &registry_key);
    tracing::info!(
        dir = %data_dir.display(),
        music = settings.music_volume,
        sfx = settings.sfx_volume,
        windowed = settings.is_windowed,
        graceful = settings.last_shutdown_was_graceful,
        "settings loaded"
    );

    // ref: DoParseCmdLine (3226-3241) -- the demo file is resolved only after
    // every switch is parsed, and a -play with no recordings is fatal.
    let demo_mode = pvz_app::demo::resolve_mode(
        &options,
        &pvz_app::demo::list_demo_dir(&data_dir),
        &data_dir,
        pvz_app::demo::now_demo_date(),
    )
    .map_err(|err| anyhow::anyhow!(err.to_string()))?;
    if demo_mode != pvz_app::demo::SessionMode::Off {
        tracing::info!(?demo_mode, "demo session");
    }

    let mut app = App::new(
        pak,
        res_dir,
        settings,
        data_dir.clone(),
        demo_mode,
        display_partner_logo,
    )?;
    if options.debug {
        app.debug = pvz_app::debug::DebugTools::new(true, options.level, options.mode);
        // also switches on the original game's cheat keys
        app.scene.cheat_keys = true;
    }
    let event_loop = EventLoop::new()?;
    event_loop.run_app(&mut app)?;
    // ref: SexyAppBase::PreTerminate + the exit path both call WriteToRegistry
    app.persist_settings();
    app.persist_demo(&data_dir)?;
    Ok(())
}
