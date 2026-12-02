//! PvZ-Portable Rust rewrite — application entry.
//!
//! M1: loads reanim/SunFlower.reanim from main.pak, plays its idle animation
//! and renders the frame draw-commands (one textured quad per visible track)
//! with wgpu.

// the scene machine lives in the lib (tested headlessly); call sites use
// the full pvz_app::scene:: path
use anyhow::{Context, Result};
use pvz_asset::PakInterface;
use pvz_reanim::{ReanimLoopType, Reanimation};
use std::collections::HashMap;
use std::path::PathBuf;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// Canvas size the reanimation is centered in (C++ board units).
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
    reanim: Option<Reanimation>,
    /// pak-backed image cache: IMAGE_REANIM_* id -> decoded RGBA
    images: HashMap<String, (Vec<u8>, (u32, u32))>,
    window_state: Option<AppWindow>,
    /// the sprite table handed to pvz-render, one entry per decoded image
    sprites: Vec<pvz_render::Sprite>,
    /// image id -> sprite index
    sprite_index: HashMap<String, u32>,
    frame_counter: u64,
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
}

fn decode_image(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    Some((rgba.into_raw(), (w, h)))
}

/// IMAGE_REANIM_FOO -> reanim/foo.png (ref: gDefLoadResPaths IMAGE_REANIM_ + reanim/)
fn image_id_to_path(id: &str) -> Option<String> {
    let stem = id.strip_prefix("IMAGE_REANIM_")?;
    Some(format!("reanim/{}.png", stem.to_ascii_lowercase()))
}

impl App {
    fn new(
        pak_path: Option<PathBuf>,
        settings: pvz_core::settings::Settings,
        data_dir: PathBuf,
        demo_mode: pvz_app::demo::SessionMode,
    ) -> Result<Self> {
        let mut images = HashMap::new();
        let mut sprites = Vec::new();
        let mut sprite_index = HashMap::new();
        let mut reanim = None;
        if let Some(pak) = &pak_path {
            let mut pi = PakInterface::new();
            pi.add_pak_file(pak)
                .with_context(|| format!("loading pak {}", pak.display()))?;
            if let Some(bytes) = pi.read("reanim/SunFlower.reanim") {
                let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes)
                    .context("parsing SunFlower.reanim")?;
                let mut r = Reanimation::new(def);
                r.play_reanim("anim_idle", ReanimLoopType::Loop, 0, 12.0);
                reanim = Some(r);
            }
            // pre-decode every reanim image the sunflower references
            if let Some(r) = &reanim {
                let mut ids: Vec<String> = r
                    .definition
                    .tracks
                    .iter()
                    .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
                    .collect();
                ids.sort();
                ids.dedup();
                for id in ids {
                    if let Some(path) = image_id_to_path(&id) {
                        if let Some(bytes) = pi.read(&path) {
                            if let Some(img) = decode_image(&bytes) {
                                let (w, h) = img.1;
                                sprite_index.insert(id.clone(), sprites.len() as u32);
                                sprites.push(pvz_render::Sprite::new(&id, w, h));
                                images.insert(id, img);
                            }
                        }
                    }
                }
            }
        }
        Ok(Self {
            reanim,
            images,
            window_state: None,
            sprites,
            sprite_index,
            frame_counter: 0,
            // ref: LawnApp::LawnApp -- the app boots to SCENE_LOADING (title);
            // the profile loads in M4's save layer (None keeps the new-game flow)
            scene: pvz_app::scene::AppSession::new(None, false, false),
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
        })
    }

    /// ref: SexyAppBase::WriteToRegistry (1082-1093) — volumes, mute, screen
    /// mode, window position, custom cursors, vsync and the clean-exit marker.
    fn persist_settings(&mut self) {
        if self.settings_saved {
            return;
        }
        self.settings_saved = true;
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
    fn logic_tick(&mut self) {
        if let Some(recorder) = &mut self.demo_recorder {
            recorder.update_count = recorder.update_count.wrapping_add(1);
        }
        if let Some(player) = &mut self.demo_player {
            player.advance_tick();
        }

        let mut events = Vec::new();
        pvz_app::scene::tick(&mut self.scene, 1.0, &mut events);
        if events.contains(&pvz_app::scene::SceneEvent::StartPlaying) {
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

    /// The click the title/selector/chooser routing understands.
    /// ref: the window_event MouseInput arm
    fn scene_click(&mut self) {
        // Only the title reacts today; the selector and chooser arms arrive with
        // the UI widget batch, so an `if` is the honest shape of the current
        // routing table.
        if self.scene.scene == pvz_app::scene::Scene::Title {
            if let pvz_ui::title::TitleAction::Start = self.scene.title.click() {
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
        let mut attrs = Window::default_attributes()
            .with_title("PvZ Portable (Rust) - M6")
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
        let window = event_loop.create_window(attrs).expect("create window");

        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window).expect("create surface");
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
        let renderer = pvz_render::Renderer::new(&device, format);
        self.window_state = Some(AppWindow {
            surface,
            device,
            queue,
            config,
            renderer,
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // ref: the C++ dispatches input to the widget manager before the board
        // update; the logic tick therefore runs before the GPU state is borrowed.
        match event {
            WindowEvent::CloseRequested => {
                // ref: SexyAppBase::PreTerminate — settings then the recording,
                // in that order, before the loop exits for good.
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
                // ref: the scene click routing (rewritten) -- the title's start
                // button and the selector's adventure door advance the flow
                match self.scene.scene {
                    pvz_app::scene::Scene::Title => {
                        if let pvz_ui::title::TitleAction::Start = self.scene.title.click() {
                            pvz_app::scene::apply_exit(
                                &mut self.scene,
                                pvz_app::scene::SceneExit::TitleDone,
                                &mut Vec::new(),
                            );
                        }
                    }
                    pvz_app::scene::Scene::Selector => {
                        let mut events = Vec::new();
                        if pvz_app::scene::selector_adventure_clicked(&mut self.scene, &mut events)
                        {
                            pvz_app::scene::apply_exit(
                                &mut self.scene,
                                pvz_app::scene::SceneExit::AdventureSelected,
                                &mut Vec::new(),
                            );
                        }
                    }
                    pvz_app::scene::Scene::SeedChoosing => {
                        // ref: SeedChooserScreen::ButtonDepress(Start) -- the
                        // placeholder commits an empty bank; the chooser UI
                        // batch replaces this
                        pvz_app::scene::apply_exit(
                            &mut self.scene,
                            pvz_app::scene::SceneExit::SeedsChosen,
                            &mut Vec::new(),
                        );
                    }
                    _ => {}
                }
            }
            WindowEvent::Resized(size) => {
                let Some(state) = self.window_state.as_mut() else {
                    return;
                };
                state.config.width = size.width.max(1);
                state.config.height = size.height.max(1);
                state.surface.configure(&state.device, &state.config);
            }
            WindowEvent::Moved(position) => {
                // ref: mPreferredX/mPreferredY are written back on exit
                self.settings.preferred_x = position.x;
                self.settings.preferred_y = position.y;
            }
            WindowEvent::RedrawRequested => {
                self.frame_counter += 1;
                // advance the animation (~60 fps vs 10 ms logic tick: update on
                // every 6th redraw approximates 10 Hz — good enough for a demo)
                if let Some(r) = &mut self.reanim {
                    if self.frame_counter % 6 == 0 {
                        r.update();
                    }
                }
                // ref: LawnApp::Update -- one 10 ms logic tick per 6 redraws
                if self.frame_counter % 6 == 0 {
                    self.logic_tick();
                }

                let Some(state) = self.window_state.as_mut() else {
                    return;
                };
                let frame = match state.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f) => f,
                    wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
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
                                load: wgpu::LoadOp::Clear(clear_color_for(self.scene.scene)),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });

                    // ref: LawnApp::Draw -- the reanimation walk emits draw
                    // commands, pvz-render batches them and the renderer submits.
                    if let Some(reanim) = &self.reanim {
                        let commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
                        let canvas =
                            pvz_render::Canvas::new(state.config.width, state.config.height);
                        let mut list = pvz_render::RenderList::new();
                        for sprite in &self.sprites {
                            list.add_sprite(sprite.clone());
                        }
                        // lazy texture upload: a sprite uploads the first time a
                        // command needs it
                        for index in 0..list.sprites.len() as u32 {
                            if state.renderer.has_texture(index) {
                                continue;
                            }
                            let id = &list.sprites[index as usize].id;
                            if let Some((rgba, (w, h))) = self.images.get(id) {
                                state.renderer.upload_texture(
                                    &state.device,
                                    &state.queue,
                                    index,
                                    *w,
                                    *h,
                                    rgba,
                                );
                            }
                        }
                        pvz_render::build_reanim_list(
                            &mut list,
                            &commands,
                            &|id| self.sprite_index.get(id).copied(),
                            &canvas,
                            pvz_render::DrawMode::Normal,
                        );
                        state
                            .renderer
                            .draw(&state.device, &state.queue, &mut rpass, &list);
                    }
                }
                state.queue.submit([enc.finish()]);
                state.queue.present(frame);
            }
            _ => {}
        }
    }
}

/// The scene's backdrop tint so the running loop shows the flow
/// (real UI texture drawing lands with the render batch).
fn clear_color_for(scene: pvz_app::scene::Scene) -> wgpu::Color {
    match scene {
        pvz_app::scene::Scene::Title => wgpu::Color {
            r: 0.05,
            g: 0.05,
            b: 0.10,
            a: 1.0,
        },
        pvz_app::scene::Scene::Selector => wgpu::Color {
            r: 0.15,
            g: 0.10,
            b: 0.05,
            a: 1.0,
        },
        pvz_app::scene::Scene::LevelIntro | pvz_app::scene::Scene::SeedChoosing => wgpu::Color {
            r: 0.55,
            g: 0.75,
            b: 0.35,
            a: 1.0,
        },
        pvz_app::scene::Scene::Playing => wgpu::Color {
            r: 0.45,
            g: 0.70,
            b: 0.30,
            a: 1.0,
        },
        pvz_app::scene::Scene::Overlay(_) => wgpu::Color {
            r: 0.10,
            g: 0.10,
            b: 0.12,
            a: 1.0,
        },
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

    let mut app = App::new(pak, settings, data_dir.clone(), demo_mode)?;
    let event_loop = EventLoop::new()?;
    event_loop.run_app(&mut app)?;
    // ref: SexyAppBase::PreTerminate + the exit path both call WriteToRegistry
    app.persist_settings();
    app.persist_demo(&data_dir)?;
    Ok(())
}
