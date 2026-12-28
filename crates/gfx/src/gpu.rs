//! Talks to the graphics card through wgpu, and to nothing else.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use wgpu::*;

use crate::canvas::{Canvas, Rect, Shape};
use crate::font::Font;
use crate::text::{Color as Tint, FontId};

pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const INK: u32 = 2048;

pub struct Gpu {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
}

impl Gpu {
    /// Find a graphics card that can draw to this surface, or to nowhere if there is none.
    /// `software` insists on a software one, for tests on machines with no card.
    pub fn new<'w>(
        make_surface: impl Fn(&Instance) -> Option<Surface<'w>>,
        software: bool,
    ) -> Result<(Gpu, Option<Surface<'w>>), String> {
        let mut why = Vec::new();
        for backends in [Backends::DX12, Backends::VULKAN] {
            let instance =
                Instance::new(InstanceDescriptor { backends, ..InstanceDescriptor::new_without_display_handle() });
            let surface = make_surface(&instance);
            for force in [software, true] {
                let options = RequestAdapterOptions {
                    power_preference: PowerPreference::HighPerformance,
                    force_fallback_adapter: force,
                    compatible_surface: surface.as_ref(),
                    ..Default::default()
                };
                let adapter = match pollster::block_on(instance.request_adapter(&options)) {
                    Ok(a) => a,
                    Err(e) => {
                        why.push(format!("{backends:?}: {e}"));
                        continue;
                    }
                };
                match pollster::block_on(adapter.request_device(&DeviceDescriptor {
                    required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
                    ..Default::default()
                })) {
                    Ok((device, queue)) => return Ok((Gpu { instance, adapter, device, queue }, surface)),
                    Err(e) => why.push(format!("{}: {e}", adapter.get_info().name)),
                }
            }
        }
        Err(format!("no graphics device could be used.\n{}", why.join("\n")))
    }

    pub fn name(&self) -> String {
        let i = self.adapter.get_info();
        format!("{} ({:?})", i.name, i.backend)
    }

    pub fn target(&self, w: u32, h: u32) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: Some("picture"),
            size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Bring a picture back from the graphics card as rows of RGBA.
    pub fn read(&self, t: &Texture) -> Vec<u8> {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            t.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            t.size(),
        );
        self.queue.submit([e.finish()]);
        buffer.slice(..).map_async(MapMode::Read, |r| r.expect("could not read the picture back"));
        self.device.poll(PollType::wait_indefinitely()).expect("the graphics device stopped answering");
        let data = buffer.slice(..).get_mapped_range().expect("could not read the picture back");
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let s = (y * row) as usize;
            out.extend_from_slice(&data[s..s + (w * 4) as usize]);
        }
        out
    }
}

pub fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut e = png::Encoder::new(file, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let rgb: Vec<u8> = rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    e.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

pub fn read_png(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    let bad = |e: png::DecodingError| std::io::Error::other(e);
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut r = png::Decoder::new(file).read_info().map_err(bad)?;
    let mut out = vec![0; r.output_buffer_size().unwrap_or(0)];
    let n = r.next_frame(&mut out).map_err(bad)?.buffer_size();
    out.truncate(n);
    Ok(out)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance2 {
    rect: [f32; 4],
    data: [f32; 4],
    color: [f32; 4],
    other: [f32; 4],
    kind: u32,
}

#[derive(Clone, Copy)]
struct Spot {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    left: i32,
    top: i32,
}

/// Draws canvases.
pub struct Painter {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    screen: Buffer,
    ink: Texture,
    spots: HashMap<(FontId, u16, u32, u8), Option<Spot>>,
    shelf: (u32, u32, u32),
    buffer: Buffer,
    room: u64,
}

fn linear(c: Tint) -> [f32; 4] {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    [f(c.0[0]), f(c.0[1]), f(c.0[2]), c.0[3]]
}

impl Painter {
    pub fn new(gpu: &Gpu, format: TextureFormat) -> Painter {
        let d = &gpu.device;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("paint"),
            source: ShaderSource::Wgsl(include_str!("paint.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: false },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pl = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes =
            vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Uint32];
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("paint"),
            layout: Some(&pl),
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance2>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: PrimitiveState { topology: PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let screen = d.create_buffer(&BufferDescriptor {
            label: None,
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ink = d.create_texture(&TextureDescriptor {
            label: Some("ink"),
            size: Extent3d { width: INK, height: INK, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let room = 4096 * std::mem::size_of::<Instance2>() as u64;
        let buffer = Self::make_buffer(d, room);
        Painter { pipeline, layout, screen, ink, spots: HashMap::new(), shelf: (0, 0, 0), buffer, room }
    }

    fn make_buffer(d: &Device, size: u64) -> Buffer {
        d.create_buffer(&BufferDescriptor {
            label: Some("shapes"),
            size,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn spot(&mut self, gpu: &Gpu, fonts: &[Font], font: FontId, glyph: u16, size: f32, part: u8) -> Option<Spot> {
        let key = (font, glyph, (size * 8.0) as u32, part);
        if let Some(s) = self.spots.get(&key) {
            return *s;
        }
        let made = fonts[font.0 as usize].raster(glyph, size, part as f32 / 4.0).and_then(|b| {
            let (w, h) = (b.w as u32, b.h as u32);
            let (mut x, mut y, mut row) = self.shelf;
            if x + w + 1 > INK {
                x = 0;
                y += row + 1;
                row = 0;
            }
            if y + h > INK {
                return None;
            }
            gpu.queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.ink,
                    mip_level: 0,
                    origin: Origin3d { x, y, z: 0 },
                    aspect: TextureAspect::All,
                },
                &b.data,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
                Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            self.shelf = (x + w + 1, y, row.max(h));
            Some(Spot { x, y, w, h, left: b.left, top: b.top })
        });
        self.spots.insert(key, made);
        made
    }

    /// Draw a canvas on top of what is there, or on a clean colour.
    pub fn paint(&mut self, gpu: &Gpu, fonts: &[Font], c: &Canvas, view: &TextureView, clear: Option<Tint>) {
        // Start the ink over when it is nearly full: only what is on screen comes back.
        if self.shelf.1 > INK - 160 {
            self.spots.clear();
            self.shelf = (0, 0, 0);
        }
        let mut all: Vec<Instance2> = Vec::new();
        let mut runs: Vec<(Option<Rect>, u32, u32)> = Vec::new();
        for b in &c.batches {
            let start = all.len() as u32;
            for s in &b.shapes {
                let z = [0.0; 4];
                match *s {
                    Shape::Fill { rect: r, color, round, soft } => all.push(Instance2 {
                        rect: [r.x, r.y, r.w, r.h],
                        data: [round.min(r.w * 0.5).min(r.h * 0.5), soft, 0.0, 0.0],
                        color: linear(color),
                        other: z,
                        kind: 0,
                    }),
                    Shape::Fade { rect: r, top, bottom } => all.push(Instance2 {
                        rect: [r.x, r.y, r.w, r.h],
                        data: z,
                        color: linear(top),
                        other: linear(bottom),
                        kind: 4,
                    }),
                    Shape::Outline { rect: r, color, round, width } => all.push(Instance2 {
                        rect: [r.x, r.y, r.w, r.h],
                        data: [round.min(r.w * 0.5).min(r.h * 0.5), 0.0, width, 0.0],
                        color: linear(color),
                        other: z,
                        kind: 2,
                    }),
                    Shape::Stroke { from, to, width, color } => all.push(Instance2 {
                        rect: [from.0, from.1, to.0, to.1],
                        data: [width, 0.0, 0.0, 0.0],
                        color: linear(color),
                        other: z,
                        kind: 3,
                    }),
                    Shape::Glyph { font, glyph, size, x, y, color } => {
                        let whole = x.floor();
                        let part = (((x - whole) * 4.0) as u8).min(3);
                        if let Some(s) = self.spot(gpu, fonts, font, glyph, size, part) {
                            all.push(Instance2 {
                                rect: [whole + s.left as f32, y.round() + s.top as f32, s.w as f32, s.h as f32],
                                data: [s.x as f32, s.y as f32, 0.0, 0.0],
                                color: linear(color),
                                other: z,
                                kind: 1,
                            });
                        }
                    }
                }
            }
            runs.push((b.clip, start, all.len() as u32));
        }
        let bytes: &[u8] = bytemuck::cast_slice(&all);
        if bytes.len() as u64 > self.room {
            self.room = (bytes.len() as u64).next_power_of_two();
            self.buffer = Self::make_buffer(&gpu.device, self.room);
        }
        gpu.queue.write_buffer(&self.buffer, 0, bytes);
        gpu.queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&[c.w, c.h, 0.0, 0.0]));
        let ink = self.ink.create_view(&Default::default());
        let group = gpu.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: self.screen.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&ink) },
            ],
        });
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let load = match clear {
                Some(c) => {
                    let l = linear(c);
                    LoadOp::Clear(wgpu::Color { r: l[0] as f64, g: l[1] as f64, b: l[2] as f64, a: 1.0 })
                }
                None => LoadOp::Load,
            };
            let mut p = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load, store: StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_pipeline(&self.pipeline);
            p.set_bind_group(0, &group, &[]);
            p.set_vertex_buffer(0, self.buffer.slice(..));
            for (clip, a, b) in runs {
                if a == b {
                    continue;
                }
                let r = clip.unwrap_or(Rect::new(0.0, 0.0, c.w, c.h));
                let (x, y) = (r.x.max(0.0).round() as u32, r.y.max(0.0).round() as u32);
                let right = (r.right().round().max(0.0) as u32).min(c.w as u32);
                let bottom = (r.bottom().round().max(0.0) as u32).min(c.h as u32);
                if right <= x || bottom <= y {
                    continue;
                }
                p.set_scissor_rect(x, y, right - x, bottom - y);
                p.draw(0..4, a..b);
            }
        }
        gpu.queue.submit([e.finish()]);
    }
}
