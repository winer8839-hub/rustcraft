use crate::{camera::Camera, hud::HudVertex, world};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const HUD_MAX_VERTS: u64 = 8192;
const SKY: wgpu::Color = wgpu::Color { r: 0.53, g: 0.75, b: 0.95, a: 1.0 };

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct WorldUniform {
    vp: [[f32; 4]; 4],
    cam: [f32; 4],
}

pub struct Renderer {
    pub backend: &'static str,
    frames: u32,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth: wgpu::TextureView,
    world_pipe: wgpu::RenderPipeline,
    world_ubuf: wgpu::Buffer,
    world_bind: wgpu::BindGroup,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    hud_pipe: wgpu::RenderPipeline,
    hud_ubuf: wgpu::Buffer,
    hud_bind: wgpu::BindGroup,
    hud_vbuf: wgpu::Buffer,
}

fn make_depth(device: &wgpu::Device, w: u32, h: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn uniform_layout(device: &wgpu::Device, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: vis,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        }],
    })
}

type Gpu = (&'static str, wgpu::Surface<'static>, wgpu::Adapter, wgpu::Device, wgpu::Queue);

fn init_gpu(window: &Arc<Window>) -> Result<Gpu, String> {
    let mut errs = String::new();
    let prev = crate::state_read().unwrap_or_default();
    let (prev_b, prev_st) = prev.split_once(':').unwrap_or(("", ""));
    let mut order: Vec<&'static str> = vec!["vulkan", "gl"];
    match prev_st {
        "ok" => order.sort_by_key(|n| *n != prev_b),
        "trying" => {
            crate::note(&format!("прошлый запуск на {prev_b} упал, пробуем другой бэкенд"));
            order.retain(|n| *n != prev_b);
        }
        _ => {}
    }
    // Проход 0: пропускаем Vulkan на PowerVR (нестабильный драйвер), если он ещё не доказал работу.
    for pass in 0..2 {
        for &name in &order {
            let backends = if name == "vulkan" { wgpu::Backends::VULKAN } else { wgpu::Backends::GL };
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..Default::default() });
            let surface = match instance.create_surface(window.clone()) {
                Ok(s) => s,
                Err(e) => {
                    errs += &format!("{name}: surface: {e}\n");
                    crate::note(&format!("{name}: surface: {e}"));
                    continue;
                }
            };
            let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })) {
                Some(a) => a,
                None => {
                    errs += &format!("{name}: нет подходящего адаптера\n");
                    crate::note(&format!("{name}: нет подходящего адаптера"));
                    continue;
                }
            };
            let info = adapter.get_info();
            crate::note(&format!("{name} адаптер: {}", info.name));
            let proven = prev_b == name && prev_st == "ok";
            if pass == 0 && name == "vulkan" && info.name.contains("PowerVR") && !proven {
                crate::note("PowerVR + Vulkan: пропускаю, сначала пробую OpenGL");
                continue;
            }
            let desc = wgpu::DeviceDescriptor {
                label: Some("rustcraft"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            };
            match pollster::block_on(adapter.request_device(&desc, None)) {
                Ok((d, q)) => {
                    crate::note(&format!("используется бэкенд: {name}"));
                    if !proven {
                        crate::state_write(&format!("{name}:trying"));
                    }
                    return Ok((name, surface, adapter, d, q));
                }
                Err(e) => {
                    errs += &format!("{name}: device: {e}\n");
                    crate::note(&format!("{name}: device: {e}"));
                }
            }
        }
    }
    Err(errs)
}

impl Renderer {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let (w, h) = (size.width.max(1), size.height.max(1));

        let (backend, surface, adapter, device, queue) = init_gpu(&window)?;

        device.on_uncaptured_error(Box::new(|e| crate::note(&format!("wgpu error: {e}"))));
        let caps = surface.get_capabilities(&adapter);
        if caps.formats.is_empty() {
            return Err("поверхность не поддерживает ни одного формата".into());
        }
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
        let mut config = surface
            .get_default_config(&adapter, w, h)
            .ok_or_else(|| "get_default_config вернул None".to_string())?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);
        crate::note(&format!("поверхность настроена: {:?} {}x{}", config.format, w, h));

        // --- мир ---
        let (verts, idx) = world::build_mesh();
        log::info!("world mesh: {} verts, {} indices", verts.len(), idx.len());
        let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world vb"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world ib"),
            contents: bytemuck::cast_slice(&idx),
            usage: wgpu::BufferUsages::INDEX,
        });

        let world_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world u"),
            size: std::mem::size_of::<WorldUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let wl = uniform_layout(&device, wgpu::ShaderStages::VERTEX);
        let world_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &wl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: world_ubuf.as_entire_binding() }],
        });
        let wshader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("world"),
            source: wgpu::ShaderSource::Wgsl(include_str!("world.wgsl").into()),
        });
        let wpl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&wl],
            push_constant_ranges: &[],
        });
        const WATTR: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let world_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("world"),
            layout: Some(&wpl),
            vertex: wgpu::VertexState {
                module: &wshader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<world::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &WATTR,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &wshader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        // --- HUD ---
        let hud_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud u"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hl = uniform_layout(&device, wgpu::ShaderStages::VERTEX);
        let hud_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &hl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: hud_ubuf.as_entire_binding() }],
        });
        let hshader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(include_str!("hud.wgsl").into()),
        });
        let hpl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&hl],
            push_constant_ranges: &[],
        });
        const HATTR: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4];
        let hud_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud"),
            layout: Some(&hpl),
            vertex: wgpu::VertexState {
                module: &hshader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &HATTR,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &hshader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let hud_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud vb"),
            size: HUD_MAX_VERTS * std::mem::size_of::<HudVertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        crate::note("пайплайны созданы");
        let depth = make_depth(&device, w, h);
        Ok(Self {
            backend, frames: 0, surface, device, queue, config, depth, world_pipe, world_ubuf, world_bind,
            vbuf, ibuf, index_count: idx.len() as u32, hud_pipe, hud_ubuf, hud_bind, hud_vbuf,
        })
    }


    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.depth = make_depth(&self.device, w, h);
    }

    pub fn render(&mut self, cam: &Camera, hud: &[HudVertex]) -> Result<(), wgpu::SurfaceError> {
        let dbg = self.frames < 3;
        self.frames += 1;
        let step = |m: &str| {
            if dbg {
                crate::note(&format!("кадр: {m}"));
            }
        };
        step("get_current_texture");
        let frame = self.surface.get_current_texture()?;
        step("texture получена");
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (w, h) = (self.config.width as f32, self.config.height as f32);

        let u = WorldUniform { vp: cam.view_proj(w / h).to_cols_array_2d(), cam: [cam.pos.x, cam.pos.y, cam.pos.z, 0.0] };
        self.queue.write_buffer(&self.world_ubuf, 0, bytemuck::bytes_of(&u));
        self.queue.write_buffer(&self.hud_ubuf, 0, bytemuck::cast_slice(&[w, h, 0.0f32, 0.0]));
        let n = hud.len().min(HUD_MAX_VERTS as usize);
        self.queue.write_buffer(&self.hud_vbuf, 0, bytemuck::cast_slice(&hud[..n]));

        step("буферы записаны");
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(SKY), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.world_pipe);
            pass.set_bind_group(0, &self.world_bind, &[]);
            pass.set_vertex_buffer(0, self.vbuf.slice(..));
            pass.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);

            pass.set_pipeline(&self.hud_pipe);
            pass.set_bind_group(0, &self.hud_bind, &[]);
            pass.set_vertex_buffer(0, self.hud_vbuf.slice(..));
            pass.draw(0..n as u32, 0..1);
        }
        step("проход записан");
        self.queue.submit(Some(enc.finish()));
        step("submit готов");
        frame.present();
        step("present готов");
        Ok(())
    }

    pub fn reconfigure(&mut self) {
        self.surface.configure(&self.device, &self.config);
    }
}
