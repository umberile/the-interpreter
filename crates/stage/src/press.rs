//! The printing press. Everything it needs is made once and kept; a print is a handful of small jobs that can be spread
//! over several frames of the window: the lamp's shadows, the carving, and last the contours and the paper.
use crate::geo::*;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use interp_gfx::{Gpu, wgpu};
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, PartialEq)]
pub struct CharU {
    pub eye: [f32; 4],
    pub lids_l: [f32; 4],
    pub lids_r: [f32; 4],
    pub gaze: [f32; 4],
    pub ink: [f32; 4],
    pub ink2: [f32; 4],
    pub mouth: [f32; 4],
    pub style: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct MatU {
    pub key: [f32; 4],
    pub amb: [f32; 4],
    pub ext: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub vp: [[f32; 4]; 4],
    pub lvp: [[[f32; 4]; 4]; 5],
    pub lamp: [f32; 4],
    pub cam: [f32; 4],
    pub fill: [f32; 4],
    pub res: [f32; 4],
    pub flags: [f32; 4],
    pub lamp2: [f32; 4],
    pub mats: [MatU; crate::props::MATERIALS],
    pub chars: [CharU; 2],
    pub parts: [[f32; 4]; 128],
}

/// How much work a print is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Quality {
    /// One sample for each pixel of a slightly smaller print.
    Low,
    /// One sample for each pixel.
    Medium,
    /// Four samples for each pixel, one on very large windows.
    High,
}
impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];
    fn shadow(self) -> u32 {
        [1024, 1536, 2048][self as usize]
    }
    /// Rows of the window the print is made for at most; taller windows get an enlarged print.
    fn rows(self) -> f32 {
        [800.0, 1440.0, 2160.0][self as usize]
    }
}

const CH: TextureFormat = TextureFormat::Rgba8Unorm;
const SEED: TextureFormat = TextureFormat::Rg16Uint;
const DEP: TextureFormat = TextureFormat::Depth32Float;
const SHD: TextureFormat = TextureFormat::Depth16Unorm;
/// Samples a print may have in all: enough for four a pixel at 1440 rows, and it bounds the memory.
const MOST: f32 = 12.5e6;

/// Triangles kept on the graphics card.
struct Batch {
    still: Buffer,
    live: Buffer,
    idx: Buffer,
    room: (u64, u64),
    parts: Vec<Part>,
}
/// The textures of one size of print.
struct Plates {
    c0: TextureView,
    c1: TextureView,
    depth: TextureView,
    seed: [TextureView; 2],
    out: [Texture; 2],
    carve: BindGroup,
    find: BindGroup,
    flood: [BindGroup; 2],
    print: BindGroup,
    show: [BindGroup; 2],
    shadows: Vec<TextureView>,
    /// Print size, samples a side, samples per design pixel.
    size: (u32, u32),
    ss: u32,
    k: f32,
    steps: Vec<u32>,
}

pub struct Press {
    shadow: RenderPipeline,
    carve: [Option<RenderPipeline>; KINDS],
    find: RenderPipeline,
    flood: RenderPipeline,
    print: RenderPipeline,
    show: Vec<(TextureFormat, RenderPipeline)>,
    show_module: ShaderModule,
    layouts: [BindGroupLayout; 6],
    globals: Buffer,
    steps: Buffer,
    window: Buffer,
    light_group: BindGroup,
    face: TextureView,
    noise: TextureView,
    cmp: Sampler,
    lin: Sampler,
    rep: Sampler,
    batches: Vec<Batch>,
    plates: Option<Plates>,
    front: usize,
    job: Option<usize>,
    shadows_stale: bool,
    lvp: [Mat4; 5],
    lamp: Vec3,
    pub drawn: Drawing,
    /// Milliseconds spent handing work to the driver, all in all. A software driver draws in there.
    pub submitting: f32,
}
/// What the last print cost, in numbers that do not depend on the machine.
#[derive(Clone, Copy, Default, Debug)]
pub struct Drawing {
    pub triangles: usize,
    pub shadow_triangles: usize,
    pub sent: usize,
}

const FACES: [(Vec3, Vec3); 5] =
    [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::NEG_Y, Vec3::Z), (Vec3::NEG_Z, Vec3::Y), (Vec3::Z, Vec3::Y)];
/// A little over 90 degrees, so that the soft edge never reads past the side of a shadow map.
const OPEN: f32 = 96.0;
pub fn light_mats(l: Vec3) -> [Mat4; 5] {
    let p = Mat4::perspective_rh(OPEN.to_radians(), 1.0, 4.0, 420.0);
    FACES.map(|(d, u)| p * Mat4::look_to_rh(l, d, u))
}
/// Can shadow map `k` see any of this ball?
fn sees(k: usize, lamp: Vec3, at: Vec3, r: f32) -> bool {
    let (d, u) = FACES[k];
    let w = d.cross(u);
    let (s, c) = (OPEN * 0.5).to_radians().sin_cos();
    let q = at - lamp;
    [u, -u, w, -w].iter().all(|a| q.dot(d * s + *a * c) > -r) && q.dot(d) > -r
}

fn noise() -> Vec<u8> {
    let mut x = 0x2545_F491u32;
    (0..256 * 256)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 24) as u8
        })
        .collect()
}

impl Press {
    pub fn new(gpu: &Gpu, face: &[&[u8]], face_dim: u32, lamp: Vec3) -> Press {
        let (dev, q) = (&gpu.device, &gpu.queue);
        let module = |label, a: &str| {
            dev.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(a.to_string().into()),
            })
        };
        let sm = module("carve", concat!(include_str!("common.wgsl"), include_str!("carve.wgsl")));
        let pm = module("print", concat!(include_str!("common.wgsl"), include_str!("print.wgsl")));
        let show_module = module("show", include_str!("show.wgsl"));
        let ub = |b, dynamic| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let tx = |b, st, vd| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture { sample_type: st, view_dimension: vd, multisampled: false },
            count: None,
        };
        let sp = |b, t| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(t),
            count: None,
        };
        let fl = TextureSampleType::Float { filterable: true };
        let (d2, arr) = (TextureViewDimension::D2, TextureViewDimension::D2Array);
        let filter = SamplerBindingType::Filtering;
        let bgl = |e: &[BindGroupLayoutEntry]| {
            dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: e })
        };
        let layouts = [
            bgl(&[ub(0, true)]),
            bgl(&[
                ub(0, false),
                tx(1, TextureSampleType::Depth, arr),
                sp(2, SamplerBindingType::Comparison),
                tx(3, fl, arr),
                sp(4, filter),
                tx(5, fl, d2),
                sp(6, filter),
            ]),
            bgl(&[ub(0, false), tx(2, fl, d2), tx(3, TextureSampleType::Depth, d2)]),
            bgl(&[ub(0, true), tx(4, TextureSampleType::Uint, d2)]),
            bgl(&[
                ub(0, false),
                tx(1, fl, d2),
                tx(2, fl, d2),
                tx(4, TextureSampleType::Uint, d2),
                sp(5, filter),
                tx(6, fl, d2),
                sp(7, filter),
            ]),
            bgl(&[ub(0, false), tx(1, fl, d2), sp(2, filter)]),
        ];
        let s_at = vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float16x4, 3 => Uint32];
        let l_at = vertex_attr_array![4 => Float32x3, 5 => Snorm16x4];
        let still = VertexBufferLayout { array_stride: 32, step_mode: VertexStepMode::Vertex, attributes: &s_at };
        let live = VertexBufferLayout { array_stride: 20, step_mode: VertexStepMode::Vertex, attributes: &l_at };
        let both = [Some(still), Some(live.clone())];
        let mk = |m: &ShaderModule,
                  layout: &BindGroupLayout,
                  vs: &str,
                  fs: Option<&str>,
                  bufs: &[Option<VertexBufferLayout>],
                  targets: &[Option<ColorTargetState>],
                  depth: Option<DepthStencilState>,
                  kind: f64| {
            let pl = dev.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            let constants = [("KIND", kind)];
            let options = PipelineCompilationOptions {
                constants: if kind < 0.0 { &[] } else { &constants },
                ..Default::default()
            };
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs.unwrap_or(vs)),
                layout: Some(&pl),
                vertex: VertexState {
                    module: m,
                    entry_point: Some(vs),
                    compilation_options: options.clone(),
                    buffers: bufs,
                },
                primitive: Default::default(),
                depth_stencil: depth,
                multisample: Default::default(),
                fragment: fs.map(|e| FragmentState {
                    module: m,
                    entry_point: Some(e),
                    compilation_options: options,
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let depth = |format, write, bias: i32| {
            Some(DepthStencilState {
                format,
                depth_write_enabled: Some(write),
                depth_compare: Some(if write { CompareFunction::Less } else { CompareFunction::LessEqual }),
                stencil: Default::default(),
                bias: DepthBiasState { constant: bias, slope_scale: if bias != 0 { 2.0 } else { 0.0 }, clamp: 0.0 },
            })
        };
        let solid = |f| Some(ColorTargetState { format: f, blend: None, write_mask: ColorWrites::ALL });
        // marks are laid over what is there by how much of the pixel they cover, and leave tone and contours alone
        let over = BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        };
        let laid = Some(ColorTargetState {
            format: CH,
            blend: Some(BlendState { color: over, alpha: over }),
            write_mask: ColorWrites::COLOR,
        });
        let shadow = mk(&sm, &layouts[0], "vs_shadow", None, &[None, Some(live)], &[], depth(SHD, true, 2), 0.0);
        let carve = [1.0, 13.0, 14.0, 15.0, 0.0, 3.0]
            .map(|k| {
                Some(mk(&sm, &layouts[1], "vs", Some("fs"), &both, &[solid(CH), solid(CH)], depth(DEP, true, 0), k))
            })
            .into_iter()
            .chain(["fs_glass", "fs_mark"].map(|entry| {
                Some(mk(
                    &sm,
                    &layouts[1],
                    "vs",
                    Some(entry),
                    &both,
                    &[
                        laid.clone(),
                        Some(ColorTargetState { format: CH, blend: None, write_mask: ColorWrites::empty() }),
                    ],
                    depth(DEP, false, 0),
                    0.0,
                ))
            }))
            .collect::<Vec<_>>()
            .try_into()
            .unwrap_or_else(|_| unreachable!());
        let find = mk(&pm, &layouts[2], "vs_full", Some("fs_seed"), &[], &[solid(SEED)], None, -1.0);
        let flood = mk(&pm, &layouts[3], "vs_full", Some("fs_flood"), &[], &[solid(SEED)], None, -1.0);
        let print = mk(&pm, &layouts[4], "vs_full", Some("fs_print"), &[], &[solid(CH)], None, -1.0);

        let buffer = |size, usage| {
            dev.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = buffer(std::mem::size_of::<Globals>() as u64, BufferUsages::UNIFORM);
        let lights = buffer(256 * 5, BufferUsages::UNIFORM);
        let steps = buffer(256 * 8, BufferUsages::UNIFORM);
        let window = buffer(32, BufferUsages::UNIFORM);
        for k in 0..8u32 {
            q.write_buffer(&steps, k as u64 * 256, bytemuck::bytes_of(&(1u32 << k)));
        }
        let lvp = light_mats(lamp);
        for (k, m) in lvp.iter().enumerate() {
            q.write_buffer(&lights, k as u64 * 256, bytemuck::bytes_of(&m.to_cols_array()));
        }
        let picture = |w: u32, layers: u32, format, rows: &[&[u8]], bpp: u32| {
            let t = dev.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d { width: w, height: w, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            for (l, d) in rows.iter().enumerate() {
                q.write_texture(
                    TexelCopyTextureInfo {
                        texture: &t,
                        mip_level: 0,
                        origin: Origin3d { x: 0, y: 0, z: l as u32 },
                        aspect: TextureAspect::All,
                    },
                    d,
                    TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: Some(w) },
                    Extent3d { width: w, height: w, depth_or_array_layers: 1 },
                );
            }
            t.create_view(&TextureViewDescriptor {
                dimension: Some(if layers > 1 { arr } else { d2 }),
                ..Default::default()
            })
        };
        let face = picture(face_dim, face.len() as u32, CH, face, 4);
        let noise = picture(256, 1, TextureFormat::R8Unorm, &[&noise()], 1);
        let sampler = |compare, mode| {
            dev.create_sampler(&SamplerDescriptor {
                compare,
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        };
        let cmp = sampler(Some(CompareFunction::LessEqual), AddressMode::ClampToEdge);
        let lin = sampler(None, AddressMode::ClampToEdge);
        let rep = sampler(None, AddressMode::Repeat);
        let light_group = dev.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &layouts[0],
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &lights,
                    offset: 0,
                    size: std::num::NonZeroU64::new(64),
                }),
            }],
        });
        Press {
            shadow,
            carve,
            find,
            flood,
            print,
            show: vec![],
            show_module,
            layouts,
            globals,
            steps,
            window,
            light_group,
            face,
            noise,
            cmp,
            lin,
            rep,
            batches: vec![],
            plates: None,
            front: 0,
            job: None,
            shadows_stale: true,
            lvp,
            lamp,
            drawn: Drawing::default(),
            submitting: 0.0,
        }
    }

    // ------------------------------------------------------------ triangles
    fn batch(gpu: &Gpu, v: u64, i: u64) -> Batch {
        let b = |size: u64, usage| {
            gpu.device.create_buffer(&BufferDescriptor {
                label: None,
                size: size.max(64).next_multiple_of(4),
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Batch {
            still: b(v * 32, BufferUsages::VERTEX),
            live: b(v * 20, BufferUsages::VERTEX),
            idx: b(i * 4, BufferUsages::INDEX),
            room: (v, i),
            parts: vec![],
        }
    }
    /// Put a whole mesh on the card in place `slot`.
    pub fn load(&mut self, gpu: &Gpu, slot: usize, m: &Mesh) {
        let (v, i) = (m.still.len() as u64, m.idx.len() as u64);
        while self.batches.len() <= slot {
            self.batches.push(Self::batch(gpu, 0, 0));
        }
        let b = &mut self.batches[slot];
        if b.room.0 < v || b.room.1 < i {
            let roomy = |x: u64| if slot > 1 { x + x / 2 } else { x };
            *b = Self::batch(gpu, roomy(v), roomy(i));
        }
        let old = std::mem::replace(&mut b.parts, m.parts.clone());
        if v > 0 {
            gpu.queue.write_buffer(&b.still, 0, bytemuck::cast_slice(&m.still));
            gpu.queue.write_buffer(&b.live, 0, bytemuck::cast_slice(&m.live));
            gpu.queue.write_buffer(&b.idx, 0, bytemuck::cast_slice(&m.idx));
        }
        let casts = |p: &[Part]| p.iter().any(|q| !q.s.is_empty());
        self.shadows_stale |= casts(&m.parts) || casts(&old);
        self.drawn.sent += m.still.len() * 52 + m.idx.len() * 4;
    }
    /// Move a stretch of points.
    pub fn bend(&mut self, gpu: &Gpu, slot: usize, first: usize, live: &[Live]) {
        gpu.queue.write_buffer(&self.batches[slot].live, first as u64 * 20, bytemuck::cast_slice(live));
        self.shadows_stale = true;
        self.drawn.sent += live.len() * 20;
    }
    pub fn parts(&mut self, slot: usize) -> &mut Vec<Part> {
        &mut self.batches[slot].parts
    }

    // ------------------------------------------------------------ paper
    /// Samples a side for a print of this size.
    fn side(q: Quality, w: f32, h: f32) -> u32 {
        if q == Quality::High && w * h * 4.0 <= MOST { 2 } else { 1 }
    }
    /// How much smaller than the window's own pixels the print is.
    pub fn scale(q: Quality, h: u32) -> f32 {
        (q.rows() / h as f32).min(1.0)
    }
    /// Set up for prints of `w` by `h` pixels. `design` is print pixels per pixel of the 1080-row design.
    pub fn paper(&mut self, gpu: &Gpu, w: u32, h: u32, design: f32, q: Quality) {
        let ss = Self::side(q, w as f32, h as f32);
        let dev = &gpu.device;
        let tex = |w: u32, h: u32, l: u32, f, u| {
            dev.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d { width: w, height: h, depth_or_array_layers: l },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: f,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | u,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let none = TextureUsages::empty();
        let (sw, sh) = (w * ss, h * ss);
        let flat = |t: Texture| t.create_view(&Default::default());
        let c0 = flat(tex(sw, sh, 1, CH, none));
        let c1 = flat(tex(sw, sh, 1, CH, none));
        let depth = flat(tex(sw, sh, 1, DEP, none));
        let (hw, hh) = (sw.div_ceil(2), sh.div_ceil(2));
        let seed = [flat(tex(hw, hh, 1, SEED, none)), flat(tex(hw, hh, 1, SEED, none))];
        let out = [(); 2].map(|_| tex(w, h, 1, CH, TextureUsages::COPY_SRC));
        let sd = q.shadow();
        let sh_t = tex(sd, sd, 5, SHD, none);
        let sh_all = sh_t.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let shadows = (0..5)
            .map(|k| {
                sh_t.create_view(&TextureViewDescriptor {
                    dimension: Some(TextureViewDimension::D2),
                    base_array_layer: k,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let view = BindingResource::TextureView;
        let bg = |l: usize, e: &[(u32, BindingResource)]| {
            let e: Vec<_> = e.iter().map(|(b, r)| BindGroupEntry { binding: *b, resource: r.clone() }).collect();
            dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.layouts[l], entries: &e })
        };
        let g = self.globals.as_entire_binding();
        let carve = bg(
            1,
            &[
                (0, g.clone()),
                (1, view(&sh_all)),
                (2, BindingResource::Sampler(&self.cmp)),
                (3, view(&self.face)),
                (4, BindingResource::Sampler(&self.lin)),
                (5, view(&self.noise)),
                (6, BindingResource::Sampler(&self.rep)),
            ],
        );
        let find = bg(2, &[(0, g.clone()), (2, view(&c1)), (3, view(&depth))]);
        let k = design * ss as f32;
        // The flood has to reach as far as the widest line: seven design pixels, on the grid of half the size.
        let reach = (7.0 * k * width_scale(design) * 0.5).ceil() as u32 + 1;
        let mut steps: Vec<u32> = (0..8u32).filter(|s| 1u32 << s <= reach.div_ceil(2)).collect();
        steps.reverse();
        let step = |k: usize| {
            bg(
                3,
                &[
                    (
                        0,
                        BindingResource::Buffer(BufferBinding {
                            buffer: &self.steps,
                            offset: 0,
                            size: std::num::NonZeroU64::new(16),
                        }),
                    ),
                    (4, view(&seed[k])),
                ],
            )
        };
        let flood = [step(0), step(1)];
        let print = bg(
            4,
            &[
                (0, g),
                (1, view(&c0)),
                (2, view(&c1)),
                (4, view(&seed[steps.len() & 1])),
                (5, BindingResource::Sampler(&self.lin)),
                (6, view(&self.noise)),
                (7, BindingResource::Sampler(&self.rep)),
            ],
        );
        let faces = [0, 1].map(|i: usize| out[i].create_view(&Default::default()));
        let show = [0, 1].map(|i: usize| {
            bg(
                5,
                &[(0, self.window.as_entire_binding()), (1, view(&faces[i])), (2, BindingResource::Sampler(&self.lin))],
            )
        });
        self.plates = Some(Plates {
            c0,
            c1,
            depth,
            seed,
            out,
            carve,
            find,
            flood,
            print,
            show,
            shadows,
            size: (w, h),
            ss,
            k,
            steps,
        });
        self.job = None;
        self.shadows_stale = true;
    }
    /// Bytes of textures and of triangles on the card.
    pub fn memory(&self) -> (usize, usize) {
        let t = self.plates.as_ref().map_or(0, |p| {
            let (w, h, s) = (p.size.0 as usize, p.size.1 as usize, p.ss as usize);
            let shadow = p.shadows.len() * 2 * map_area(p);
            w * h * s * s * 12 + w * h * s * s * 2 + w * h * 8 + shadow
        });
        (t, self.batches.iter().map(|b| b.room.0 as usize * 52 + b.room.1 as usize * 4).sum())
    }
    pub fn samples(&self) -> usize {
        self.plates.as_ref().map_or(0, |p| p.size.0 as usize * p.size.1 as usize * (p.ss * p.ss) as usize)
    }

    // ------------------------------------------------------------ printing
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    /// Make the next print draw its shadows again even if nothing moved.
    pub fn stale(&mut self) {
        self.shadows_stale = true;
    }
    /// Start a print. The triangles must be in place, and nothing may change until `step` says it is done.
    pub fn begin(&mut self, gpu: &Gpu, g: &mut Globals) {
        let Some(p) = &self.plates else { return };
        g.res = [(p.size.0 * p.ss) as f32, (p.size.1 * p.ss) as f32, p.ss as f32, p.k];
        g.flags[2] = width_scale(p.k / p.ss as f32);
        g.lvp = self.lvp.map(|m| m.to_cols_array_2d());
        for a in &mut g.parts {
            // from the picture's own -1..1 to samples
            a[0] = (a[0] * 0.5 + 0.5) * g.res[0];
            a[1] = (0.5 - a[1] * 0.5) * g.res[1];
        }
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(g));
        self.job = Some(if self.shadows_stale { 0 } else { 1 });
    }
    /// The next bite of the print. True when it is finished and in front.
    pub fn step(&mut self, gpu: &Gpu) -> bool {
        let (Some(at), Some(p)) = (self.job, &self.plates) else { return false };
        let mut e = gpu.device.create_command_encoder(&Default::default());
        let clear = |v: Color| Operations { load: LoadOp::Clear(v), store: StoreOp::Store };
        let depth = |view| {
            Some(RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }),
                stencil_ops: None,
            })
        };
        match at {
            0 => {
                let mut n = 0;
                for (k, v) in p.shadows.iter().enumerate() {
                    let mut r = e.begin_render_pass(&RenderPassDescriptor {
                        depth_stencil_attachment: depth(v),
                        ..Default::default()
                    });
                    r.set_pipeline(&self.shadow);
                    r.set_bind_group(0, &self.light_group, &[k as u32 * 256]);
                    for b in &self.batches {
                        if b.parts.iter().all(|q| q.s.is_empty()) {
                            continue;
                        }
                        r.set_vertex_buffer(1, b.live.slice(..));
                        r.set_index_buffer(b.idx.slice(..), IndexFormat::Uint32);
                        for q in b.parts.iter().filter(|q| !q.s.is_empty() && sees(k, self.lamp, q.at, q.r)) {
                            r.draw_indexed(q.s.clone(), 0, 0..1);
                            n += q.s.len() / 3;
                        }
                    }
                }
                self.drawn.shadow_triangles = n;
                self.shadows_stale = false;
            }
            1 => {
                let ca = |v| {
                    Some(RenderPassColorAttachment {
                        view: v,
                        depth_slice: None,
                        resolve_target: None,
                        ops: clear(Color::TRANSPARENT),
                    })
                };
                let mut r = e.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[ca(&p.c0), ca(&p.c1)],
                    depth_stencil_attachment: depth(&p.depth),
                    ..Default::default()
                });
                r.set_bind_group(0, &p.carve, &[]);
                let mut n = 0;
                for (k, pipe) in self.carve.iter().enumerate() {
                    let Some(pipe) = pipe else { continue };
                    r.set_pipeline(pipe);
                    for b in &self.batches {
                        let mut set = false;
                        for q in b.parts.iter().filter(|q| q.kind as usize == k && !q.i.is_empty()) {
                            if !set {
                                r.set_vertex_buffer(0, b.still.slice(..));
                                r.set_vertex_buffer(1, b.live.slice(..));
                                r.set_index_buffer(b.idx.slice(..), IndexFormat::Uint32);
                                set = true;
                            }
                            r.draw_indexed(q.i.clone(), 0, 0..1);
                            n += q.i.len() / 3;
                        }
                    }
                }
                self.drawn.triangles = n;
            }
            _ => {
                let mut full = |pipe: &RenderPipeline, b: &BindGroup, off: &[u32], to: &TextureView| {
                    let mut r = e.begin_render_pass(&RenderPassDescriptor {
                        color_attachments: &[Some(RenderPassColorAttachment {
                            view: to,
                            depth_slice: None,
                            resolve_target: None,
                            ops: clear(Color::BLACK),
                        })],
                        ..Default::default()
                    });
                    r.set_pipeline(pipe);
                    r.set_bind_group(0, b, off);
                    r.draw(0..3, 0..1);
                };
                full(&self.find, &p.find, &[], &p.seed[0]);
                for (i, s) in p.steps.iter().enumerate() {
                    full(&self.flood, &p.flood[i & 1], &[s * 256], &p.seed[1 - (i & 1)]);
                }
                let back = 1 - self.front;
                full(&self.print, &p.print, &[], &p.out[back].create_view(&Default::default()));
                self.front = back;
            }
        }
        self.submit(gpu, e);
        self.job = if at >= 2 { None } else { Some(at + 1) };
        self.job.is_none()
    }
    /// The finished print.
    pub fn print(&self) -> Option<&Texture> {
        self.plates.as_ref().map(|p| &p.out[self.front])
    }

    /// Lay the print under the window. `at` is the place in the print that comes to the window's corner, `scale` print
    /// pixels per window pixel, `veil` how far it is inked over.
    pub fn show(&mut self, gpu: &Gpu, to: &TextureView, format: TextureFormat, at: [f32; 2], scale: f32, veil: f32) {
        if !self.show.iter().any(|s| s.0 == format) {
            let dev = &gpu.device;
            let pl = dev.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&self.layouts[5])],
                immediate_size: 0,
            });
            let part = |e| (Some(e), PipelineCompilationOptions::default());
            let (v, f) = (part("vs"), part("fs"));
            let pipe = dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("show"),
                layout: Some(&pl),
                vertex: VertexState {
                    module: &self.show_module,
                    entry_point: v.0,
                    compilation_options: v.1,
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &self.show_module,
                    entry_point: f.0,
                    compilation_options: f.1,
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
            self.show.push((format, pipe));
        }
        let Some(p) = &self.plates else { return };
        let linear = format.remove_srgb_suffix() != format
            || matches!(format, TextureFormat::Rgba16Float | TextureFormat::Rgba32Float);
        let exact = scale == 1.0 && at.iter().all(|a| a.fract() == 0.0);
        let w = [at[0], at[1], scale, scale, veil, linear as u32 as f32, exact as u32 as f32, 0.0];
        gpu.queue.write_buffer(&self.window, 0, bytemuck::cast_slice(&w));
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let mut r = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
                })],
                ..Default::default()
            });
            r.set_pipeline(&self.show.iter().find(|s| s.0 == format).unwrap().1);
            r.set_bind_group(0, &p.show[self.front], &[]);
            r.draw(0..3, 0..1);
        }
        self.submit(gpu, e);
    }
}

impl Press {
    fn submit(&mut self, gpu: &Gpu, e: CommandEncoder) {
        let e = e.finish();
        let t = std::time::Instant::now();
        gpu.queue.submit([e]);
        self.submitting += t.elapsed().as_secs_f32() * 1000.0;
    }
}
fn map_area(p: &Plates) -> usize {
    let t = p.shadows[0].texture();
    t.width() as usize * t.height() as usize
}
/// Drawn lines shrink with the window, but not below what an eye can follow.
fn width_scale(design: f32) -> f32 {
    (0.74 / design).max(1.0)
}
