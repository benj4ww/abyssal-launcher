/// High-Performance WGPU Renderer:
/// - Offscreen HDR/RGBA16Float or RGBA8Unorm framebuffer + Depth32Float buffer
/// - Frustum Culling per 32x32x32 chunk
/// - 64-bit Bitpacked Greedy Voxel Pipeline
/// - 3D Line & Particle Pipeline (Target selection hologram + hit bursts)
/// - Fullscreen Post-Process Pass (Neon Bloom, Motion Blur, Chromatic Aberration, CRT Scanlines)
/// - Egui HUD Overlay Pass

use std::sync::Arc;
use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3, Vec4};
use rustc_hash::FxHashMap;
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::hud::VisualConfig;
use crate::mesher::{GreedyMeshOutput, PackedVertex, CHUNK_SIZE};
use crate::particles::LineVertex;
use crate::texture::{generate_procedural_atlas, ATLAS_HEIGHT, ATLAS_WIDTH};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct GlobalUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    pub sun_dir: [f32; 4],
    pub params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct ChunkUniform {
    pub chunk_offset: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct PostUniforms {
    pub fx0: [f32; 4],
    pub fx1: [f32; 4],
    pub fx2: [f32; 4],
}

pub struct GpuChunkMesh {
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
    pub index_count: u32,
    pub vertex_count: usize,
    pub raw_faces: u32,
    pub greedy_quads: u32,
    pub bind_group: wgpu::BindGroup,
}

pub struct Renderer {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub size: winit::dpi::PhysicalSize<u32>,

    // Voxel pipeline
    pub voxel_pipeline: wgpu::RenderPipeline,
    pub line_pipeline: wgpu::RenderPipeline,
    pub global_buf: wgpu::Buffer,
    pub global_bind_group: wgpu::BindGroup,
    pub chunk_bgl: wgpu::BindGroupLayout,
    pub chunk_meshes: FxHashMap<IVec3, GpuChunkMesh>,

    // Dynamic line/particle vertex buffer
    pub line_buf: wgpu::Buffer,
    pub line_capacity: usize,

    // Offscreen render target + Post-processing
    pub depth_view: wgpu::TextureView,
    pub offscreen_view: wgpu::TextureView,
    pub post_bgl: wgpu::BindGroupLayout,
    pub post_sampler: wgpu::Sampler,
    pub post_buf: wgpu::Buffer,
    pub post_bind_group: wgpu::BindGroup,
    pub post_pipeline: wgpu::RenderPipeline,

    // Egui overlay
    pub egui_renderer: egui_wgpu::Renderer,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("Failed to create WGPU surface");

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("No suitable GPU adapter found");

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Abyssal Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                },
                None,
            )
            .await
            .expect("Failed to request GPU device");

        let caps = surface.get_capabilities(&adapter);
        let surface_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        // Choose Immediate (uncapped FPS) if available, fallback to Mailbox or Fifo
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &config);

        // Procedural 256x256 Pixel-Art Atlas
        let atlas_bytes = generate_procedural_atlas();
        let atlas_tex = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("Voxel Texture Atlas"),
                size: wgpu::Extent3d {
                    width: ATLAS_WIDTH,
                    height: ATLAS_HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &atlas_bytes,
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Nearest Pixel Sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let global_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Global Uniforms"),
            contents: bytemuck::cast_slice(&[GlobalUniforms {
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                camera_pos: [0.0; 4],
                sun_dir: [0.4, 0.85, 0.3, 0.0],
                params: [0.0, 0.0045, 0.0, 0.0],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let global_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Global BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let global_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Global BG"),
            layout: &global_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: global_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
            ],
        });

        let chunk_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Chunk BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let voxel_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Voxel & Line Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/voxel.wgsl").into()),
        });

        let voxel_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Voxel Layout"),
            bind_group_layouts: &[&global_bgl, &chunk_bgl],
            push_constant_ranges: &[],
        });

        let voxel_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Greedy Voxel Pipeline"),
            layout: Some(&voxel_layout),
            vertex: wgpu::VertexState {
                module: &voxel_shader,
                entry_point: "vs_voxel",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<PackedVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Uint32,
                        },
                        wgpu::VertexAttribute {
                            offset: 4,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Uint32,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &voxel_shader,
                entry_point: "fs_voxel",
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let line_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Line Layout"),
            bind_group_layouts: &[&global_bgl],
            push_constant_ranges: &[],
        });

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3D Line & Particle Pipeline"),
            layout: Some(&line_layout),
            vertex: wgpu::VertexState {
                module: &voxel_shader,
                entry_point: "vs_line",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x3,
                        },
                        wgpu::VertexAttribute {
                            offset: 12,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &voxel_shader,
                entry_point: "fs_line",
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let line_capacity = 16384;
        let line_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic Line Buffer"),
            size: (line_capacity * std::mem::size_of::<LineVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Offscreen Scene & Depth Attachments
        let (offscreen_view, depth_view) =
            Self::create_offscreen_targets(&device, config.width, config.height, config.format);

        let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Post Linear Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let post_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Post Uniforms"),
            contents: bytemuck::cast_slice(&[PostUniforms {
                fx0: [0.0, 1.15, 0.35, 0.85],
                fx1: [0.0, 0.0, 0.25, 0.45],
                fx2: [config.width as f32, config.height as f32, 0.0, 0.0],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Post BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let post_bind_group =
            Self::create_post_bind_group(&device, &post_bgl, &offscreen_view, &post_sampler, &post_buf);

        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Post Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });

        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post Layout"),
            bind_group_layouts: &[&post_bgl],
            push_constant_ranges: &[],
        });

        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Post Process Pipeline"),
            layout: Some(&post_layout),
            vertex: wgpu::VertexState {
                module: &post_shader,
                entry_point: "vs_post",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: "fs_post",
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let egui_renderer = egui_wgpu::Renderer::new(&device, config.format, None, 1);

        Self {
            surface,
            device,
            queue,
            config,
            size,
            voxel_pipeline,
            line_pipeline,
            global_buf,
            global_bind_group,
            chunk_bgl,
            chunk_meshes: FxHashMap::default(),
            line_buf,
            line_capacity,
            depth_view,
            offscreen_view,
            post_bgl,
            post_sampler,
            post_buf,
            post_bind_group,
            post_pipeline,
            egui_renderer,
        }
    }

    fn create_offscreen_targets(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> (wgpu::TextureView, wgpu::TextureView) {
        let extent = wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        };

        let color_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Offscreen Scene Color"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Buffer"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        (
            color_tex.create_view(&wgpu::TextureViewDescriptor::default()),
            depth_tex.create_view(&wgpu::TextureViewDescriptor::default()),
        )
    }

    fn create_post_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        offscreen_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        post_buf: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Post BG"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(offscreen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: post_buf.as_entire_binding(),
                },
            ],
        })
    }

    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.size = new_size;
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);

            let (off_v, dep_v) = Self::create_offscreen_targets(
                &self.device,
                self.config.width,
                self.config.height,
                self.config.format,
            );
            self.offscreen_view = off_v;
            self.depth_view = dep_v;
            self.post_bind_group = Self::create_post_bind_group(
                &self.device,
                &self.post_bgl,
                &self.offscreen_view,
                &self.post_sampler,
                &self.post_buf,
            );
        }
    }

    pub fn upload_chunk_meshes(&mut self, batches: Vec<(IVec3, GreedyMeshOutput)>) {
        for (coord, mesh) in batches {
            if mesh.indices.is_empty() {
                self.chunk_meshes.remove(&coord);
                continue;
            }

            let vertex_buf = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Chunk Packed VB"),
                    contents: bytemuck::cast_slice(&mesh.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });

            let index_buf = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Chunk IB"),
                    contents: bytemuck::cast_slice(&mesh.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });

            let offset = (coord * CHUNK_SIZE as i32).as_vec3();
            let u_buf = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Chunk Offset UB"),
                    contents: bytemuck::cast_slice(&[ChunkUniform {
                        chunk_offset: [offset.x, offset.y, offset.z, 0.0],
                    }]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });

            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Chunk BG"),
                layout: &self.chunk_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: u_buf.as_entire_binding(),
                }],
            });

            self.chunk_meshes.insert(
                coord,
                GpuChunkMesh {
                    vertex_buf,
                    index_buf,
                    index_count: mesh.indices.len() as u32,
                    vertex_count: mesh.vertices.len(),
                    raw_faces: mesh.raw_faces_merged,
                    greedy_quads: mesh.greedy_quads_out,
                    bind_group,
                },
            );
        }
    }

    pub fn render_frame(
        &mut self,
        window: &Window,
        view_proj: Mat4,
        cam_pos: Vec3,
        cam_dir: Vec3,
        vel_yaw: f32,
        vel_pitch: f32,
        is_sprinting: bool,
        time: f32,
        vis: &VisualConfig,
        lines: &[LineVertex],
        egui_ctx: &egui::Context,
        egui_output: egui::FullOutput,
    ) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let swapchain_view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let sun_rad = vis.sun_angle_deg.to_radians();
        let sun_dir = Vec3::new(sun_rad.cos() * 0.6, sun_rad.sin(), 0.35).normalize();

        // Update Global Uniforms
        self.queue.write_buffer(
            &self.global_buf,
            0,
            bytemuck::cast_slice(&[GlobalUniforms {
                view_proj: view_proj.to_cols_array_2d(),
                camera_pos: [cam_pos.x, cam_pos.y, cam_pos.z, 1.0],
                sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
                params: [
                    time,
                    vis.fog_density,
                    vis.wireframe_grid,
                    if vis.fullbright { 1.0 } else { 0.0 },
                ],
            }]),
        );

        // Update Post-Processing Uniforms
        self.queue.write_buffer(
            &self.post_buf,
            0,
            bytemuck::cast_slice(&[PostUniforms {
                fx0: [
                    time,
                    vis.bloom_strength,
                    vis.chromatic_aberration,
                    vis.motion_blur,
                ],
                fx1: [vel_yaw, vel_pitch, vis.scanlines, vis.vignette],
                fx2: [
                    self.config.width as f32,
                    self.config.height as f32,
                    if vis.night_vision { 1.0 } else { 0.0 },
                    if is_sprinting { 1.0 } else { 0.0 },
                ],
            }]),
        );

        // Upload 3D Line & Particle vertices
        let line_count = lines.len().min(self.line_capacity);
        if line_count > 0 {
            self.queue
                .write_buffer(&self.line_buf, 0, bytemuck::cast_slice(&lines[..line_count]));
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Abyssal Frame Encoder"),
            });

        // --------------------------------------------------------------------
        // PASS 1: 3D Greedy Voxel World + Particles into Offscreen Target
        // --------------------------------------------------------------------
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Offscreen Voxel Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.offscreen_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.05,
                            b: 0.11,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            rpass.set_pipeline(&self.voxel_pipeline);
            rpass.set_bind_group(0, &self.global_bind_group, &[]);

            let half_chunk = (CHUNK_SIZE as f32) * 0.5;
            let radius_sq = (CHUNK_SIZE as f32 * 0.88).powi(2);

            for (coord, mesh) in &self.chunk_meshes {
                // Fast sphere-cone & clip-space frustum culling
                let center = (coord.as_vec3() + Vec3::splat(0.5)) * (CHUNK_SIZE as f32);
                let to_chunk = center - cam_pos;
                let dist_sq = to_chunk.length_squared();
                if dist_sq > radius_sq * 4.0 && to_chunk.normalize().dot(cam_dir) < -0.35 {
                    continue;
                }
                let clip = view_proj * Vec4::from((center, 1.0));
                if clip.w > 0.0 {
                    let ndc_limit = clip.w + half_chunk * 1.6;
                    if clip.x.abs() > ndc_limit || clip.y.abs() > ndc_limit {
                        continue;
                    }
                }

                rpass.set_bind_group(1, &mesh.bind_group, &[]);
                rpass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                rpass.set_index_buffer(mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                rpass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }

            // Draw 3D Neon Block Selection Wireframe + Particles
            if line_count > 0 {
                rpass.set_pipeline(&self.line_pipeline);
                rpass.set_bind_group(0, &self.global_bind_group, &[]);
                rpass.set_vertex_buffer(0, self.line_buf.slice(..));
                rpass.draw(0..(line_count as u32), 0..1);
            }
        }

        // --------------------------------------------------------------------
        // PASS 2: Post-Processing Shader (Bloom, Motion Blur, Chromatic, CRT)
        // --------------------------------------------------------------------
        {
            let mut post_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Post Process Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swapchain_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            post_pass.set_pipeline(&self.post_pipeline);
            post_pass.set_bind_group(0, &self.post_bind_group, &[]);
            post_pass.draw(0..3, 0..1);
        }

        // --------------------------------------------------------------------
        // PASS 3: Cyberpunk Telemetry & Tryhard PvP HUD (egui)
        // --------------------------------------------------------------------
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: window.scale_factor() as f32,
        };

        for (id, image_delta) in &egui_output.textures_delta.set {
            self.egui_renderer
                .update_texture(&self.device, &self.queue, *id, image_delta);
        }

        let paint_jobs =
            egui_ctx.tessellate(egui_output.shapes, egui_output.pixels_per_point);

        self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let mut ui_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Egui HUD Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swapchain_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.egui_renderer
                .render(&mut ui_pass, &paint_jobs, &screen_descriptor);
        }

        for id in &egui_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(())
    }
}

