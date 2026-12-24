//! The GPU half: wgpu pipelines, texture cache and batch submission.
//!
//! Split from `lib.rs` so the geometry/batching half stays dependency-free and
//! testable headlessly. Nothing here makes decisions the pure half does not
//! already encode: it uploads textures, binds them, and draws the triangles
//! [`crate::quad_triangles`] produces.

use std::collections::HashMap;

use crate::{BlendFactor, DrawMode, RenderList};
use pvz_core::rect::Rect;

/// The vertex format the shader consumes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    alpha: f32,
    tint: [f32; 3],
    /// 0 = sample the texture, 1 = sample its whitened variant
    /// (RGB -> white, alpha kept). // ref: FilterEffectDoWhite.
    whiten: f32,
}

/// `pos`, `uv`, a per-vertex alpha multiply and a per-vertex RGB tint.
///
/// The C++ multiplies the sprite by the draw colour (`DrawTrack`'s
/// `theColor.mAlpha` for reanimations, `SetColorizeImages(true)` +
/// `SetColor` for the title screen's logo fades), which the SWTri variants
/// carry as global-alpha/colorize flags. Here both are per-vertex attributes,
/// so one batch can hold quads of different alphas and tints without a uniform
/// rebind.
///
/// The attribute table lives in a constant so a layout test can assert it
/// against the struct: a shader input the descriptor does not feed panics at
/// first pipeline creation as a wgpu validation error.
const GPU_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 5] = [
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
    wgpu::VertexAttribute {
        shader_location: 2,
        offset: 16,
        format: wgpu::VertexFormat::Float32,
    },
    wgpu::VertexAttribute {
        shader_location: 3,
        offset: 20,
        format: wgpu::VertexFormat::Float32x3,
    },
    wgpu::VertexAttribute {
        shader_location: 4,
        offset: 32,
        format: wgpu::VertexFormat::Float32,
    },
];

const SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) alpha: f32,
    @location(2) tint: vec3f,
    @location(3) whiten: f32,
};

@vertex
fn vs_main(
    @location(0) p: vec2f,
    @location(1) uv: vec2f,
    @location(2) alpha: f32,
    @location(3) tint: vec3f,
    @location(4) whiten: f32,
) -> VsOut {
    var out: VsOut;
    out.pos = vec4f(p, 0.0, 1.0);
    out.uv = uv;
    out.alpha = alpha;
    out.tint = tint;
    out.whiten = whiten;
    return out;
}

@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var tex: texture_2d<f32>;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let sampled = textureSample(tex, samp, in.uv);
    // mix the sample toward white first: that is the FILTER_EFFECT_WHITE
    // copy the C++ overlay pass samples, and the tint multiplies in after.
    // ref: FilterEffectDoWhite (FilterEffect.cpp:140-146) keeps alpha.
    let whitened = mix(sampled.rgb, vec3(1.0), in.whiten);
    // WGSL cannot assign to a swizzle, so build the result in one expression
    return vec4f(whitened * in.tint, sampled.a * in.alpha);
}
"#;

/// One uploaded texture plus the bind group that reads it.
pub struct GpuTexture {
    pub bind_group: wgpu::BindGroup,
    pub width: u32,
    pub height: u32,
}

/// The renderer: owns everything that needs a device.
pub struct Renderer {
    pipeline_normal: wgpu::RenderPipeline,
    pipeline_additive: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The wrap-around sampler the pool caustic texture needs
    /// (ref: mCausticImage->mRenderFlags |= RenderImageFlag_Repeat).
    sampler_repeat: wgpu::Sampler,
    vertex_buf: wgpu::Buffer,
    /// room for this many vertices before the buffer is reallocated
    vertex_capacity: usize,
    pub format: wgpu::TextureFormat,
    textures: HashMap<u32, GpuTexture>,
    /// A 1x1 opaque-white texture the solid-fill batches sample.
    ///
    /// ref: `Graphics::FillRect` -- a fill has no texture. Binding this white
    /// pixel and letting the vertex tint supply the colour gives exactly that
    /// result without a second pipeline.
    white: GpuTexture,
}

/// Map a canvas-pixel clip to a surface-pixel scissor rect, intersected with
/// the frame viewport when one is set. `None` means the scissor is empty.
fn clip_to_scissor(clip: Rect, list: &RenderList) -> Option<(u32, u32, u32, u32)> {
    let (sx, sy, ox, oy) = match list.viewport {
        Some([vx, vy, vw, vh]) => (
            vw / crate::Canvas::GAME_WIDTH,
            vh / crate::Canvas::GAME_HEIGHT,
            vx,
            vy,
        ),
        None => (1.0, 1.0, 0.0, 0.0),
    };
    let mut x0 = ox + clip.x as f32 * sx;
    let mut y0 = oy + clip.y as f32 * sy;
    let mut x1 = ox + (clip.x + clip.width) as f32 * sx;
    let mut y1 = oy + (clip.y + clip.height) as f32 * sy;
    if let Some([vx, vy, vw, vh]) = list.viewport {
        x0 = x0.max(vx);
        y0 = y0.max(vy);
        x1 = x1.min(vx + vw);
        y1 = y1.min(vy + vh);
    } else {
        // no viewport recorded: the canvas maps 1:1 onto the target, so keep
        // the scissor inside the 800x600 canvas to stay valid for the pass
        x0 = x0.max(0.0);
        y0 = y0.max(0.0);
        x1 = x1.min(crate::Canvas::GAME_WIDTH);
        y1 = y1.min(crate::Canvas::GAME_HEIGHT);
    }
    let x = x0.floor().max(0.0) as u32;
    let y = y0.floor().max(0.0) as u32;
    let x1 = x1.ceil().max(0.0) as u32;
    let y1 = y1.ceil().max(0.0) as u32;
    if x1 <= x || y1 <= y {
        return None;
    }
    Some((x, y, x1 - x, y1 - y))
}

/// Create a texture, write `rgba` into it and build its bind group.
fn upload_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> GpuTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pvz-sprite-texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pvz-sprite-bind-group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
        ],
    });
    GpuTexture {
        bind_group,
        width,
        height,
    }
}

/// Map a blend factor to the wgpu one.
fn to_wgpu_factor(factor: BlendFactor) -> wgpu::BlendFactor {
    match factor {
        BlendFactor::Zero => wgpu::BlendFactor::Zero,
        BlendFactor::One => wgpu::BlendFactor::One,
        BlendFactor::SrcAlpha => wgpu::BlendFactor::SrcAlpha,
        BlendFactor::OneMinusSrcAlpha => wgpu::BlendFactor::OneMinusSrcAlpha,
    }
}

/// ref: GLInterface::SetDrawMode (1191-1197) — one pipeline per mode.
fn blend_state(mode: DrawMode) -> wgpu::BlendState {
    let ((src_c, dst_c), (src_a, dst_a)) = mode.blend_factors();
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: to_wgpu_factor(src_c),
            dst_factor: to_wgpu_factor(dst_c),
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: to_wgpu_factor(src_a),
            dst_factor: to_wgpu_factor(dst_a),
            operation: wgpu::BlendOperation::Add,
        },
    }
}

impl Renderer {
    /// Build the pipelines for one surface format.
    ///
    /// `queue` is needed up front for the 1x1 white texel the solid-fill
    /// batches sample.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pvz-sprite-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pvz-sprite-bgl"),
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

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pvz-sprite-layout"),
            // wgpu 30 takes an Option per layout slot
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let make_pipeline = |mode: DrawMode, label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<GpuVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &GPU_VERTEX_ATTRIBUTES,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend_state(mode)),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                // wgpu 30 renamed the multiview selector
                multiview_mask: None,
                cache: None,
            })
        };

        let pipeline_normal = make_pipeline(DrawMode::Normal, "pvz-sprite-normal");
        let pipeline_additive = make_pipeline(DrawMode::Additive, "pvz-sprite-additive");

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pvz-sprite-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sampler_repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pvz-sprite-sampler-repeat"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });

        let vertex_capacity = 4096;
        let vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pvz-sprite-vertices"),
            size: (vertex_capacity * std::mem::size_of::<GpuVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // a 1x1 opaque white texel for the solid-fill batches
        let white = upload_rgba(
            device,
            queue,
            &bind_group_layout,
            &sampler,
            1,
            1,
            &[0xFF, 0xFF, 0xFF, 0xFF],
        );

        Self {
            pipeline_normal,
            pipeline_additive,
            bind_group_layout,
            sampler,
            sampler_repeat,
            vertex_buf,
            vertex_capacity,
            format,
            textures: HashMap::new(),
            white,
        }
    }

    /// Upload (or replace) a texture for a sprite index.
    pub fn upload_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sprite: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.upload_texture_with_repeat(device, queue, sprite, width, height, rgba, false);
    }

    /// Upload (or replace) a texture, choosing the wrap-around sampler for
    /// textures flagged `repeat` (the pool caustics).
    #[allow(clippy::too_many_arguments)]
    pub fn upload_texture_with_repeat(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sprite: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
        repeat: bool,
    ) {
        let sampler = if repeat {
            &self.sampler_repeat
        } else {
            &self.sampler
        };
        let texture = upload_rgba(
            device,
            queue,
            &self.bind_group_layout,
            sampler,
            width,
            height,
            rgba,
        );
        self.textures.insert(sprite, texture);
    }

    pub fn has_texture(&self, sprite: u32) -> bool {
        self.textures.contains_key(&sprite)
    }

    /// The vertices a batch expands into, with the per-quad alpha applied.
    /// Kept public and GPU-free so the batching contract can be asserted in
    /// tests without a device.
    pub fn batch_vertices(batch: &crate::Batch) -> Vec<GpuVertex> {
        let mut out = Vec::with_capacity(batch.quads.len() * 6);
        for batched in &batch.quads {
            for (vertex, alpha) in batched.vertices() {
                out.push(GpuVertex {
                    pos: vertex.pos,
                    uv: vertex.uv,
                    alpha,
                    tint: batched.tint,
                    whiten: batched.whiten,
                });
            }
        }
        out
    }

    /// Draw one list into an existing render pass.
    ///
    /// Batches whose texture is missing are skipped: the app uploads lazily and
    /// a sprite without a texture simply has nothing to sample.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        list: &RenderList,
    ) {
        // the frame targets the list's 4:3 viewport: clamp viewport and
        // scissor to it so nothing paints into the letterbox border
        if let Some([vx, vy, vw, vh]) = list.viewport {
            let x = vx.max(0.0).round() as u32;
            let y = vy.max(0.0).round() as u32;
            let w = vw.max(1.0).round() as u32;
            let h = vh.max(1.0).round() as u32;
            pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, w, h);
        }
        let total_quads = list.quad_count();
        if total_quads == 0 {
            return;
        }
        let needed = total_quads * 6;
        if needed > self.vertex_capacity {
            self.vertex_capacity = needed.next_power_of_two();
            self.vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pvz-sprite-vertices"),
                size: (self.vertex_capacity * std::mem::size_of::<GpuVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }

        // All batches land in ONE vertex-buffer write and each draw references
        // its own slice: `queue.write_buffer` is scheduled at the next submit,
        // so writing offset 0 per batch would leave only the LAST batch's
        // vertices in the buffer and every earlier batch would draw with them
        // (observed: the title backdrop vanished once the frame grew past two
        // batches). The C++ SWTri built one triangle stream per frame too.
        let mut scratch: Vec<GpuVertex> = Vec::with_capacity(needed);
        // one entry per drawable batch
        struct BatchDraw<'a> {
            start: u32,
            count: u32,
            pipeline: &'a wgpu::RenderPipeline,
            texture: &'a GpuTexture,
            clip: Option<Rect>,
        }
        let mut plan: Vec<BatchDraw> = Vec::new();
        for batch in list.batches.iter() {
            // a solid fill samples the 1x1 white texture; a sprite batch needs
            // its texture uploaded or it has nothing to sample
            let texture = match batch.sprite {
                Some(sprite) => match self.textures.get(&sprite) {
                    Some(texture) => texture,
                    None => continue,
                },
                None => &self.white,
            };
            let start = scratch.len() as u32;
            let mut count = 0u32;
            for batched in &batch.quads {
                for (vertex, alpha) in batched.vertices() {
                    scratch.push(GpuVertex {
                        pos: vertex.pos,
                        uv: vertex.uv,
                        alpha,
                        tint: batched.tint,
                        whiten: batched.whiten,
                    });
                    count += 1;
                }
            }
            if count == 0 {
                continue;
            }
            let pipeline = match batch.draw_mode {
                DrawMode::Normal => &self.pipeline_normal,
                DrawMode::Additive => &self.pipeline_additive,
            };
            plan.push(BatchDraw {
                start,
                count,
                pipeline,
                texture,
                clip: batch.clip,
            });
        }
        if plan.is_empty() {
            return;
        }
        queue.write_buffer(&self.vertex_buf, 0, bytemuck::cast_slice(&scratch));
        pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
        for draw in plan {
            // every batch carries the canvas-pixel clip it was pushed under;
            // the C++ ClipRect becomes a GPU scissor so even rotated
            // reanimation portrait quads clip exactly
            match draw.clip {
                Some(clip) => match clip_to_scissor(clip, list) {
                    Some((x, y, w, h)) => pass.set_scissor_rect(x, y, w, h),
                    None => continue,
                },
                None => {
                    if let Some([vx, vy, vw, vh]) = list.viewport {
                        pass.set_scissor_rect(
                            vx.max(0.0).round() as u32,
                            vy.max(0.0).round() as u32,
                            vw.max(1.0).round() as u32,
                            vh.max(1.0).round() as u32,
                        );
                    }
                }
            }
            pass.set_pipeline(draw.pipeline);
            pass.set_bind_group(0, &draw.texture.bind_group, &[]);
            pass.draw(draw.start..(draw.start + draw.count), 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{quad_from_matrix, CelUv, Matrix3};

    #[test]
    fn blend_state_maps_normal_and_additive() {
        let normal = blend_state(DrawMode::Normal);
        assert_eq!(normal.color.src_factor, wgpu::BlendFactor::SrcAlpha);
        assert_eq!(normal.color.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);

        let additive = blend_state(DrawMode::Additive);
        assert_eq!(additive.color.src_factor, wgpu::BlendFactor::SrcAlpha);
        assert_eq!(additive.color.dst_factor, wgpu::BlendFactor::One);
    }

    #[test]
    fn a_canvas_clip_maps_to_a_surface_scissor() {
        let mut list = RenderList::new();
        list.viewport = Some([0.0, 0.0, 1600.0, 1200.0]);
        // 2x surface: clip (100, 50, 200, 100) -> scissor (200, 100, 400, 200)
        assert_eq!(
            clip_to_scissor(Rect::new(100, 50, 200, 100), &list),
            Some((200, 100, 400, 200))
        );
        // a clip starting above the canvas is clamped to the viewport
        assert_eq!(
            clip_to_scissor(Rect::new(-50, -20, 100, 100), &list),
            Some((0, 0, 100, 160))
        );
        // fully outside -> no draw
        assert_eq!(clip_to_scissor(Rect::new(900, 700, 10, 10), &list), None);
    }

    #[test]
    fn batch_vertices_apply_the_quad_alpha() {
        let uv = CelUv {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
        };
        let quad = quad_from_matrix(&Matrix3::identity(), (10.0, 10.0), uv);
        let batch = crate::Batch {
            sprite: Some(0),
            draw_mode: DrawMode::Normal,
            clip: None,
            quads: vec![
                crate::BatchedQuad::new(quad, 0.5),
                crate::BatchedQuad {
                    quad,
                    alpha: 1.0,
                    tint: [1.0, 0.5, 0.25],
                    whiten: 0.0,
                    corners: None,
                },
            ],
        };
        let vertices = Renderer::batch_vertices(&batch);
        assert_eq!(vertices.len(), 12, "two quads x six vertices");
        for vertex in &vertices[..6] {
            assert_eq!(vertex.alpha, 0.5);
            assert_eq!(vertex.tint, [1.0, 1.0, 1.0]);
        }
        for vertex in &vertices[6..] {
            assert_eq!(vertex.alpha, 1.0);
            assert_eq!(vertex.tint, [1.0, 0.5, 0.25]);
        }
    }

    #[test]
    fn the_vertex_layout_matches_the_shader_locations() {
        // 2 floats pos + 2 floats uv + 1 float alpha + 3 floats tint + 1 float whiten
        assert_eq!(std::mem::size_of::<GpuVertex>(), 36);
        // and the field order is what the pipeline descriptor claims
        let vertex = GpuVertex {
            pos: [1.0, 2.0],
            uv: [3.0, 4.0],
            alpha: 5.0,
            tint: [6.0, 7.0, 8.0],
            whiten: 9.0,
        };
        let bytes = bytemuck::bytes_of(&vertex);
        let (words, _) = bytes.as_chunks::<4>();
        let floats: Vec<f32> = words.iter().map(|c| f32::from_le_bytes(*c)).collect();
        assert_eq!(floats, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    }

    #[test]
    fn the_attribute_table_matches_the_vertex_struct() {
        // the shader's @location(N) inputs must each get a descriptor entry at
        // the matching offset: a missing one panics at pipeline creation as a
        // wgpu validation error (the "Location[4] ... not provided" class)
        let expected: [(u64, wgpu::VertexFormat); 5] = [
            (0, wgpu::VertexFormat::Float32x2),
            (8, wgpu::VertexFormat::Float32x2),
            (16, wgpu::VertexFormat::Float32),
            (20, wgpu::VertexFormat::Float32x3),
            (32, wgpu::VertexFormat::Float32),
        ];
        for (index, (offset, format)) in expected.iter().enumerate() {
            let attribute = &GPU_VERTEX_ATTRIBUTES[index];
            assert_eq!(
                (
                    attribute.shader_location,
                    attribute.offset,
                    attribute.format
                ),
                (index as u32, *offset, *format),
                "attribute {} drifted from GpuVertex",
                index
            );
        }
    }
}
