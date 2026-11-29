//! PvZ-Portable Rust rewrite — application entry (M0: winit + wgpu smoke test).
//!
//! M0 goal: open a window, load an image from the user's main.pak (or a loose
//! PNG given on the command line) and display it centered on a dark background.

use anyhow::{Context, Result};
use pvz_asset::pak::PakInterface;
use std::path::PathBuf;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// Runtime state created once the window exists.
struct AppWindow {
    window: Window,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    vertex_buf: wgpu::Buffer,
    img_size: (f32, f32),
}

/// Fullscreen-triangle-style quad with UVs, positioned by image aspect in the shader.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
}

const QUAD: [Vertex; 6] = [
    Vertex { pos: [-1.0, -1.0], uv: [0.0, 1.0] },
    Vertex { pos: [ 1.0, -1.0], uv: [1.0, 1.0] },
    Vertex { pos: [ 1.0,  1.0], uv: [1.0, 0.0] },
    Vertex { pos: [-1.0, -1.0], uv: [0.0, 1.0] },
    Vertex { pos: [ 1.0,  1.0], uv: [1.0, 0.0] },
    Vertex { pos: [-1.0,  1.0], uv: [0.0, 0.0] },
];

const SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs_main(@location(0) p: vec2f, @location(1) uv: vec2f) -> VsOut {
    var out: VsOut;
    out.pos = vec4f(p, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var tex: texture_2d<f32>;

// Preserve aspect ratio: fit the 800x600-ish image inside the window.
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    return textureSample(tex, samp, in.uv);
}
"#;

struct App {
    pak: Option<PakInterface>,
    image_rgba: Option<(Vec<u8>, (u32, u32))>,
    window_state: Option<AppWindow>,
}

impl App {
    fn new(pak_path: Option<PathBuf>, loose_png: Option<PathBuf>) -> Result<Self> {
        // Resource discovery order (mirrors the C++ loader): explicit -resdir
        // style arg -> main.pak next to the executable -> loose files.
        let (pak, image_rgba) = match (pak_path, loose_png) {
            (_, Some(png)) => (None, Some(load_png_file(&png)?)),
            (Some(pak), _) => {
                let mut pi = PakInterface::new();
                pi.add_pak_file(&pak)
                    .with_context(|| format!("loading pak {}", pak.display()))?;
                // Try a few well-known images inside main.pak.
                let candidates = [
                    "images/reanim/zombie_charred.png",
                    "images/interface/boot_screen.png",
                    "images/background1.jpg",
                    "images/seedbank.png",
                ];
                let mut found = None;
                for c in candidates {
                    tracing::info!(candidate = c, "probing pak entry");
                    if let Some(bytes) = pi.read(c) {
                        if let Some(img) = decode_image(&bytes) {
                            found = Some(img);
                            break;
                        }
                    }
                }
                (Some(pi), found)
            }
            (None, None) => (None, None),
        };
        Ok(Self {
            pak,
            image_rgba,
            window_state: None,
        })
    }
}

fn decode_image(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    Some((rgba.into_raw(), (w, h)))
}

fn load_png_file(path: &PathBuf) -> Result<(Vec<u8>, (u32, u32))> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    decode_image(&bytes).context("decoding image file")
}

fn load_default_image() -> (Vec<u8>, (u32, u32)) {
    // No game data available: synthesize a checkerboard so the window still shows something.
    let (w, h) = (256u32, 192u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let checker = ((x / 16) + (y / 16)) % 2 == 0;
            let (r, g, b) = if checker { (60, 120, 60) } else { (30, 60, 30) };
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    (data, (w, h))
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window_state.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("PvZ Portable (Rust) - M0")
            .with_inner_size(winit::dpi::LogicalSize::new(800.0f64, 600.0f64));
        let window = event_loop
            .create_window(attrs)
            .expect("create window");

        let (w, h) = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(&window)
            .expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("no suitable GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("pvz-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        }))
        .expect("request device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: w.width.max(1),
            height: h.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let (img_data, (iw, ih)) = self
            .image_rgba
            .take()
            .unwrap_or_else(load_default_image);
        let tex_size = wgpu::Extent3d {
            width: iw,
            height: ih,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pak-image"),
            size: tex_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &img_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * iw),
                rows_per_image: Some(ih),
            },
            tex_size,
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest, // pixel-art crispness
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pvz-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bind-group-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pipeline-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pvz-pipeline"),
            layout: Some(&pl_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            shader_location: 0,
                            offset: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            shader_location: 1,
                            offset: 8,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bind-group"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        let vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quad-vertices"),
            size: (std::mem::size_of::<Vertex>() * QUAD.len()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vertex_buf, 0, bytemuck::cast_slice(&QUAD));

        self.window_state = Some(AppWindow {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            bind_group,
            vertex_buf,
            img_size: (iw as f32, ih as f32),
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.window_state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.config.width = size.width.max(1);
                state.config.height = size.height.max(1);
                state.surface.configure(&state.device, &state.config);
            }
            WindowEvent::RedrawRequested => {
                let frame = match state.surface.get_current_texture() {
                    Ok(f) => f,
                    Err(_) => {
                        state.surface.configure(&state.device, &state.config);
                        return;
                    }
                };
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut enc = state
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("frame-encoder"),
                    });
                {
                    let mut rpass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("clear+quad"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.08,
                                    g: 0.15,
                                    b: 0.08,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    rpass.set_pipeline(&state.pipeline);
                    rpass.set_bind_group(0, &state.bind_group, &[]);
                    rpass.set_vertex_buffer(0, state.vertex_buf.slice(..));
                    rpass.draw(0..6, 0..1);
                }
                state.queue.submit([enc.finish()]);
                frame.present();
            }
            _ => {}
        }
    }
}

fn parse_args() -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    let mut args = std::env::args().skip(1);
    let mut pak = None;
    let mut png = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-pak" => pak = args.next().map(PathBuf::from),
            "-img" => png = args.next().map(PathBuf::from),
            other => {
                // Bare path ending in .pak is treated as a pak file.
                if other.to_ascii_lowercase().ends_with(".pak") {
                    pak = Some(PathBuf::from(other));
                }
            }
        }
    }
    Some((pak, png))
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let (pak, png) = parse_args().unwrap_or((None, None));
    if pak.is_none() {
        // Default: main.pak next to the executable (C++ resource convention).
        if let Ok(exe) = std::env::current_exe() {
            let cand = exe.parent().unwrap().join("main.pak");
            if cand.is_file() {
                pak = Some(cand);
            }
        }
    }
    if let Some(p) = &pak {
        tracing::info!(pak = %p.display(), "using pak");
    } else {
        tracing::info!("no main.pak found; showing synthetic checkerboard");
    }

    let app = App::new(pak, png)?;
    let event_loop = EventLoop::new()?;
    event_loop.run_app(app)?;
    Ok(())
}
