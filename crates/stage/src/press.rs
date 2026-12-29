//! The printing press. Everything it needs is made once and kept; a print is a handful of passes that can be spread
//! over several frames of the window: the lamp's shadows, the carving, the contours and the paper. A pass that is too
//! long for one frame is made in upright strips.
use crate::clock::Clock;
use crate::geo::*;
use crate::lay::Lay;
use crate::work::Meter;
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
    /// How far the lines come up that a frown, raised brows, a moved mouth and lifted cheeks bring.
    pub ink: [f32; 4],
    /// The inner ends of the brows, own left first, then the outer ones.
    pub ink2: [f32; 4],
    pub mouth: [f32; 4],
    /// Beard, ink on the chin, and the corners of the mouth.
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

const CH: TextureFormat = TextureFormat::Rgba8Unorm;
const SEED: TextureFormat = TextureFormat::Rg16Uint;
const DEP: TextureFormat = TextureFormat::Depth32Float;
const SHD: TextureFormat = TextureFormat::Depth16Unorm;
/// The ink, in the numbers a screen takes.
const INK: [f64; 3] = [0.068, 0.056, 0.050];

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
    out: [Finished; 2],
    /// Which of the two is printed on next.
    turn: usize,
    carve: BindGroup,
    find: BindGroup,
    flood: [BindGroup; 2],
    print: BindGroup,
    shadows: Vec<TextureView>,
    lay: Lay,
    /// Samples in all, samples a side for each pixel of the print, samples per design pixel.
    samples: (u32, u32),
    side: f32,
    k: f32,
    steps: Vec<u32>,
    /// They hold a whole print, so that a part of it can be printed over.
    whole: bool,
}
/// A print that can be laid under the window. It outlives the plates it was made on.
#[derive(Clone)]
struct Finished {
    paper: Texture,
    show: BindGroup,
    lay: Lay,
}
/// One pass of a print.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pass {
    /// One of the five maps of the lamp's shadows.
    Shadow(usize),
    Carve,
    /// Where the contours are, and then in steps how near the nearest is.
    Find,
    Flood(usize),
    Print,
}
impl Pass {
    pub const KINDS: usize = 9;
    /// Passes of one kind take equally long.
    pub fn kind(self) -> usize {
        match self {
            Pass::Shadow(k) => k,
            Pass::Carve => 5,
            Pass::Find => 6,
            Pass::Flood(_) => 7,
            Pass::Print => 8,
        }
    }
    /// Shadows are nearly all triangles, and nothing is won by cutting them up.
    pub fn in_strips(self) -> bool {
        !matches!(self, Pass::Shadow(_))
    }
}
/// The print being made: how far it is, and the only parts of it that change, in samples, unless all
/// of it is new.
struct Job {
    passes: Vec<Pass>,
    at: usize,
    /// How many columns of this pass are there already.
    done: u32,
    whole: bool,
    patches: Vec<Patch>,
}
/// Narrower strips cost more in triangles than they save in samples.
const NARROW: f32 = 1.0 / 24.0;
/// A piece of the picture, from the first sample to the one after the last.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Patch {
    pub from: [i32; 2],
    pub to: [i32; 2],
}
impl Patch {
    fn wider(self, by: f32) -> Patch {
        let b = by.ceil() as i32;
        Patch { from: self.from.map(|x| x - b), to: self.to.map(|x| x + b) }
    }
    /// The same piece in a texture that is `by` times as large, as a corner and a size.
    fn on(self, by: f32, size: (u32, u32)) -> [u32; 4] {
        let f = |x: i32, n: u32| ((x as f32 * by).floor().max(0.0) as u32).min(n);
        let c = |x: i32, n: u32| ((x as f32 * by).ceil().max(0.0) as u32).min(n);
        let (x, y) = (f(self.from[0], size.0), f(self.from[1], size.1));
        [x, y, c(self.to[0], size.0) - x, c(self.to[1], size.1) - y]
    }
    fn touches(&self, o: &Patch) -> bool {
        (0..2).all(|k| self.from[k] < o.to[k] && o.from[k] < self.to[k])
    }
}

pub struct Press {
    shadow: RenderPipeline,
    carve: [RenderPipeline; KINDS],
    wipe: RenderPipeline,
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
    face: Option<TextureView>,
    noise: TextureView,
    cmp: Sampler,
    lin: Sampler,
    rep: Sampler,
    batches: Vec<Batch>,
    plates: Option<Plates>,
    front: Option<Finished>,
    job: Option<Job>,
    /// The camera of the print being made, to see which parts a patch touches.
    vp: Mat4,
    shadows_stale: bool,
    lvp: [Mat4; 5],
    lamp: Vec3,
    pub drawn: Drawing,
    /// Milliseconds spent handing work to the driver, all in all. A software driver draws in there.
    pub submitting: f32,
    /// How long each program took to compile, in milliseconds.
    pub compiled: Vec<(&'static str, f32)>,
}
/// What the last print cost, in numbers that do not depend on the machine.
#[derive(Clone, Copy, Default, Debug)]
pub struct Drawing {
    pub triangles: usize,
    pub shadow_triangles: usize,
    pub sent: usize,
    /// How much of the picture was printed, from 0 to 1.
    pub part: f32,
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

/// How long the programs take to compile, compared with each other.
fn work_of(program: &str) -> u32 {
    match program {
        "fs_face" => 23,
        "fs_print" => 19,
        "fs_thing" | "fs_table" | "fs_hand" => 17,
        "fs_cloth" | "fs_hair" => 14,
        "fs_mark" | "fs_seed" => 8,
        "fs_flood" => 5,
        _ => 1,
    }
}
impl Press {
    /// What all of them are on the meter.
    pub const PROGRAMS: u32 = 3000;

    /// Compile everything. It can take a while with some drivers, and may happen on any thread. The programs that lay a
    /// print under a window of these formats are made at once, for others when they are first needed.
    pub fn new(gpu: &Gpu, lamp: Vec3, formats: &[TextureFormat], meter: &Meter) -> Press {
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
                  layout: Option<&BindGroupLayout>,
                  vs: &str,
                  fs: Option<&str>,
                  bufs: &[Option<VertexBufferLayout>],
                  targets: &[Option<ColorTargetState>],
                  depth: Option<DepthStencilState>| {
            let groups = [layout];
            let pl = dev.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: if layout.is_some() { &groups } else { &[] },
                immediate_size: 0,
            });
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs.unwrap_or(vs)),
                layout: Some(&pl),
                vertex: VertexState {
                    module: m,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: bufs,
                },
                primitive: Default::default(),
                depth_stencil: depth,
                multisample: Default::default(),
                fragment: fs.map(|e| FragmentState {
                    module: m,
                    entry_point: Some(e),
                    compilation_options: Default::default(),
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
        let laid = [
            Some(ColorTargetState {
                format: CH,
                blend: Some(BlendState { color: over, alpha: over }),
                write_mask: ColorWrites::COLOR,
            }),
            Some(ColorTargetState { format: CH, blend: None, write_mask: ColorWrites::empty() }),
        ];
        let two = [solid(CH), solid(CH)];
        let cut = |entry: &'static str| mk(&sm, Some(&layouts[1]), "vs", Some(entry), &both, &two, depth(DEP, true, 0));
        let mark =
            |entry: &'static str| mk(&sm, Some(&layouts[1]), "vs", Some(entry), &both, &laid, depth(DEP, false, 0));
        let flat = |l: Option<usize>, vs: &str, entry: &'static str, to: &[Option<ColorTargetState>], d| {
            mk(&pm, l.map(|k| &layouts[k]), vs, Some(entry), &[], to, d)
        };
        // Compiling is the slow part, so it is shared between a few threads.
        type Make<'a> = Box<dyn Fn() -> RenderPipeline + Send + Sync + 'a>;
        let mut list: Vec<(&'static str, Make)> = vec![(
            "shadow",
            Box::new(|| {
                mk(&sm, Some(&layouts[0]), "vs_shadow", None, &[None, Some(live.clone())], &[], depth(SHD, true, 2))
            }),
        )];
        for entry in ["fs_face", "fs_cloth", "fs_hand", "fs_hair", "fs_thing", "fs_table"] {
            list.push((entry, Box::new(move || cut(entry))));
        }
        for entry in ["fs_glass", "fs_mark"] {
            list.push((entry, Box::new(move || mark(entry))));
        }
        let wiped = DepthStencilState { depth_compare: Some(CompareFunction::Always), ..depth(DEP, true, 0).unwrap() };
        list.push(("fs_wipe", Box::new(|| flat(None, "vs_wipe", "fs_wipe", &two, Some(wiped.clone())))));
        list.push(("fs_seed", Box::new(|| flat(Some(2), "vs_full", "fs_seed", &[solid(SEED)], None))));
        list.push(("fs_flood", Box::new(|| flat(Some(3), "vs_full", "fs_flood", &[solid(SEED)], None))));
        list.push(("fs_print", Box::new(|| flat(Some(4), "vs_full", "fs_print", &[solid(CH)], None))));
        for f in formats {
            list.push(("show", Box::new(|| laying(dev, &layouts[5], &show_module, *f))));
        }
        // The longest first, so that no thread is left alone with one at the end.
        let mut order: Vec<usize> = (0..list.len()).collect();
        order.sort_by_key(|k| std::cmp::Reverse(work_of(list[*k].0)));
        let all: u32 = list.iter().map(|l| work_of(l.0)).sum();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let made = std::sync::Mutex::new(vec![]);
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(8) {
                s.spawn(|| {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&k) = order.get(k) else { break };
                        let (name, f) = &list[k];
                        let t = std::time::Instant::now();
                        let p = f();
                        made.lock().unwrap().push((k, *name, p, t.elapsed().as_secs_f32() * 1000.0));
                        meter.add(Press::PROGRAMS * work_of(name) / all);
                    }
                });
            }
        });
        let mut made = made.into_inner().unwrap();
        made.sort_by_key(|m| m.0);
        let compiled = made.iter().map(|m| (m.1, m.3)).collect();
        // in the order they were listed
        let mut made = made.into_iter().map(|m| m.2);
        let mut get = || made.next().unwrap();
        let shadow = get();
        let carve = [(); KINDS].map(|_| get());
        let (wipe, find, flood, print) = (get(), get(), get(), get());
        let show = formats.iter().copied().zip(made).collect();
        drop(list);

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
        let noise = picture(gpu, 256, TextureFormat::R8Unorm, &[&noise()], 1);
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
            wipe,
            find,
            flood,
            print,
            show,
            show_module,
            layouts,
            globals,
            steps,
            window,
            light_group,
            face: None,
            noise,
            cmp,
            lin,
            rep,
            batches: vec![],
            plates: None,
            front: None,
            job: None,
            vp: Mat4::IDENTITY,
            shadows_stale: true,
            lvp,
            lamp,
            drawn: Drawing::default(),
            submitting: 0.0,
            compiled,
        }
    }
    /// The ink charts of the faces, two layers for each person. They must be there before the first print.
    pub fn charts(&mut self, gpu: &Gpu, face: &[&[u8]], dim: u32) {
        self.face = Some(picture(gpu, dim, CH, face, 4));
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
    /// Get plates for prints of this layout. What was printed last stays under the window until a print on the new
    /// plates is finished.
    pub fn paper(&mut self, gpu: &Gpu, lay: &Lay) {
        let ((w, h), side) = (lay.print(), lay.side());
        let design = lay.design();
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
        let (sw, sh) = lay.samples();
        let flat = |t: Texture| t.create_view(&Default::default());
        let c0 = flat(tex(sw, sh, 1, CH, none));
        let c1 = flat(tex(sw, sh, 1, CH, none));
        let depth = flat(tex(sw, sh, 1, DEP, none));
        let (hw, hh) = (sw.div_ceil(2), sh.div_ceil(2));
        let seed = [flat(tex(hw, hh, 1, SEED, none)), flat(tex(hw, hh, 1, SEED, none))];
        let out = [(); 2].map(|_| tex(w, h, 1, CH, none));
        let sd = lay.quality.shadow();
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
                (3, view(self.face.as_ref().expect("the charts of the faces come first"))),
                (4, BindingResource::Sampler(&self.lin)),
                (5, view(&self.noise)),
                (6, BindingResource::Sampler(&self.rep)),
            ],
        );
        let find = bg(2, &[(0, g.clone()), (2, view(&c1)), (3, view(&depth))]);
        let k = design * side;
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
        let out = out.map(|paper| {
            let on = paper.create_view(&Default::default());
            let show = bg(
                5,
                &[
                    (0, self.window.as_entire_binding()),
                    (1, BindingResource::TextureView(&on)),
                    (2, BindingResource::Sampler(&self.lin)),
                ],
            );
            Finished { paper, show, lay: *lay }
        });
        self.plates = Some(Plates {
            c0,
            c1,
            depth,
            seed,
            out,
            turn: 0,
            carve,
            find,
            flood,
            print,
            shadows,
            lay: *lay,
            samples: (sw, sh),
            side,
            k,
            steps,
            whole: false,
        });
        self.job = None;
        self.shadows_stale = true;
    }
    /// Is there a whole print on these plates, so that a part of it can be printed over?
    pub fn whole(&self) -> bool {
        self.plates.as_ref().is_some_and(|p| p.whole)
    }
    /// Forget what was printed: the window shows nothing but ink until the next print is finished.
    pub fn clear(&mut self) {
        self.front = None;
        if let Some(p) = &mut self.plates {
            p.whole = false;
        }
    }
    /// The layout of the plates, if there are any.
    pub fn lay(&self) -> Option<Lay> {
        self.plates.as_ref().map(|p| p.lay)
    }
    /// Bytes of textures and of triangles on the card.
    pub fn memory(&self) -> (usize, usize) {
        let t = self.plates.as_ref().map_or(0, |p| {
            let (samples, print) = (p.samples.0 as usize * p.samples.1 as usize, p.lay.print());
            // two plates and the depth, two grids of a quarter of the size, two prints, five maps of shadows
            samples * 12 + samples * 2 + print.0 as usize * print.1 as usize * 8 + p.shadows.len() * 2 * map_area(p)
        });
        (t, self.batches.iter().map(|b| b.room.0 as usize * 52 + b.room.1 as usize * 4).sum())
    }

    // ------------------------------------------------------------ printing
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    /// Make the next print draw its shadows again even if nothing moved.
    pub fn stale(&mut self) {
        self.shadows_stale = true;
    }
    /// Start a print. The triangles must be in place, and nothing may change until `step` says it is done. With
    /// `boxes` only these boxes of the room are different from the last print, and nothing in them throws a shadow.
    pub fn begin(&mut self, gpu: &Gpu, g: &mut Globals, boxes: Option<&[(Vec3, Vec3)]>) {
        let Some(p) = &self.plates else { return };
        let (w, h) = (p.samples.0 as f32, p.samples.1 as f32);
        g.res = [w, h, p.side, p.k];
        g.flags[2] = width_scale(p.k / p.side);
        g.lvp = self.lvp.map(|m| m.to_cols_array_2d());
        for a in &mut g.parts {
            // from the picture's own -1..1 to samples
            a[0] = (a[0] * 0.5 + 0.5) * w;
            a[1] = (0.5 - a[1] * 0.5) * h;
        }
        self.vp = Mat4::from_cols_array_2d(&g.vp);
        let whole = boxes.is_none() || !p.whole || self.shadows_stale;
        let patches = if whole { vec![] } else { patches(&self.vp, p.samples, boxes.unwrap_or_default()) };
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(g));
        let mut passes = vec![];
        if self.shadows_stale {
            passes.extend((0..p.shadows.len()).map(Pass::Shadow));
        }
        passes.extend([Pass::Carve, Pass::Find]);
        passes.extend((0..p.steps.len()).map(Pass::Flood));
        passes.push(Pass::Print);
        self.job = Some(Job { passes, at: 0, done: 0, whole, patches });
    }
    /// The next pass, and how much of the picture there is still to do in it, from 0 to 1.
    pub fn next(&self) -> Option<(Pass, f32)> {
        let (j, p) = (self.job.as_ref()?, self.plates.as_ref()?);
        let pass = j.passes[j.at];
        let all = p.samples.0 as f32 * p.samples.1 as f32;
        let part = |r: &Patch| {
            let [_, _, w, h] = r.on(1.0, p.samples);
            w as f32 * h as f32 / all
        };
        let left = match pass {
            Pass::Shadow(_) => 1.0,
            _ if j.whole => 1.0 - j.done as f32 / p.wide(pass).0 as f32,
            _ => j.patches.iter().map(part).sum::<f32>().min(1.0),
        };
        Some((pass, left))
    }
    /// How often a whole print makes a pass of this kind.
    pub fn times(&self, kind: usize) -> usize {
        if kind == 7 { self.plates.as_ref().map_or(5, |p| p.steps.len()) } else { 1 }
    }
    /// Is the print being made a whole one?
    pub fn wholly(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.whole)
    }
    /// Write down the next pass, or as much of it as `share` of the picture. True when the print is finished, and in
    /// front as soon as this has been sent.
    pub fn bite(&mut self, e: &mut CommandEncoder, share: f32, clock: Option<&mut Clock>) -> bool {
        let (Some(job), Some(p)) = (&self.job, &self.plates) else { return false };
        let (whole, patches, pass) = (job.whole, &job.patches, job.passes[job.at]);
        // The strip, and whether it is the last.
        let (width, height) = p.wide(pass);
        let columns = (width as f32 * share.max(NARROW)).ceil() as u32;
        let from = job.done;
        let to = if whole && pass.in_strips() { (from + columns).min(width) } else { width };
        // A sliver at the end is not worth another go.
        let to = if (width - to) as f32 <= width as f32 * NARROW { width } else { to };
        let strip = [from, 0, to - from, height];
        let times = clock.and_then(|c| if whole { c.stamp(pass, strip[2] as f32 / width as f32) } else { None });
        // What is there already of a pass stays.
        let fresh = whole && from == 0;
        let clear =
            |v: Color| Operations { load: if fresh { LoadOp::Clear(v) } else { LoadOp::Load }, store: StoreOp::Store };
        let depth = |view, load| {
            Some(RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations { load, store: StoreOp::Store }),
                stencil_ops: None,
            })
        };
        let mut full = |pipe: &RenderPipeline, b: &BindGroup, off: &[u32], to: &TextureView, on: &[[u32; 4]], times| {
            let mut r = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: clear(Color::BLACK),
                })],
                timestamp_writes: times,
                ..Default::default()
            });
            r.set_pipeline(pipe);
            r.set_bind_group(0, b, off);
            for [x, y, w, h] in on {
                r.set_scissor_rect(*x, *y, *w, *h);
                r.draw(0..3, 0..1);
            }
        };
        // A patch changes the paper as far from it as the widest line reaches, and to know the edges there they have to
        // be looked for a little further out.
        let wide = width_scale(p.k / p.side) * p.k;
        let paper = |r: &Patch| r.wider(9.0 * wide + 6.0);
        let on = |f: &dyn Fn(&Patch) -> [u32; 4]| if whole { vec![strip] } else { patches.iter().map(f).collect() };
        let flood = 2.0 * p.steps.iter().map(|s| 1u32 << s).sum::<u32>() as f32;
        let edges = |r: &Patch| paper(r).wider(8.0 * wide + 6.0 + 2.0 * flood).on(0.5, (width, height));
        match pass {
            Pass::Shadow(k) => {
                let mut n = 0;
                let mut r = e.begin_render_pass(&RenderPassDescriptor {
                    depth_stencil_attachment: depth(&p.shadows[k], LoadOp::Clear(1.0)),
                    timestamp_writes: times,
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
                self.drawn.shadow_triangles = if k == 0 { n } else { self.drawn.shadow_triangles + n };
                self.shadows_stale = k + 1 < p.shadows.len();
            }
            Pass::Carve => {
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
                    depth_stencil_attachment: depth(&p.depth, if fresh { LoadOp::Clear(1.0) } else { LoadOp::Load }),
                    timestamp_writes: times,
                    ..Default::default()
                });
                let mut n = 0;
                let all = [Patch { from: [from as i32, 0], to: [to as i32, height as i32] }];
                for patch in if whole { &all[..] } else { patches } {
                    let [x, y, w, h] = patch.on(1.0, p.samples);
                    r.set_scissor_rect(x, y, w, h);
                    if !whole {
                        r.set_pipeline(&self.wipe);
                        r.draw(0..3, 0..1);
                    }
                    let everything = whole && strip[2] == width;
                    r.set_bind_group(0, &p.carve, &[]);
                    for (k, pipe) in self.carve.iter().enumerate() {
                        r.set_pipeline(pipe);
                        for b in &self.batches {
                            let mut set = false;
                            for q in b.parts.iter().filter(|q| q.kind as usize == k && !q.i.is_empty()) {
                                if !everything && !seen(&self.vp, p.samples, q).touches(patch) {
                                    continue;
                                }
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
                }
                self.drawn.triangles = if from == 0 { n } else { self.drawn.triangles + n };
            }
            Pass::Find => full(&self.find, &p.find, &[], &p.seed[0], &on(&edges), times),
            Pass::Flood(i) => {
                let step = p.steps[i] * 256;
                full(&self.flood, &p.flood[i & 1], &[step], &p.seed[1 - (i & 1)], &on(&edges), times);
            }
            Pass::Print => {
                // All of a print goes on the other sheet; a patch goes over the one that is showing, in one go.
                let turn = if whole { p.turn } else { 1 - p.turn };
                let to = p.out[turn].paper.create_view(&Default::default());
                let on = on(&|r| paper(r).on(1.0 / p.side, p.lay.print()));
                full(&self.print, &p.print, &[], &to, &on, times);
                self.drawn.part = if whole { 1.0 } else { self.next().map_or(1.0, |n| n.1) };
            }
        }
        let job = self.job.as_mut().unwrap();
        if to < width {
            job.done = to;
            return false;
        }
        (job.at, job.done) = (job.at + 1, 0);
        if job.at < job.passes.len() {
            return false;
        }
        self.job = None;
        if whole {
            let p = self.plates.as_mut().unwrap();
            self.front = Some(p.out[p.turn].clone());
            (p.turn, p.whole) = (1 - p.turn, true);
        }
        true
    }

    /// Lay the finished print under a window laid out like `lay`, or ink if there is none. `veil` is how far it is
    /// inked over. `quick` reads an enlarged print once for each pixel instead of nine times: not quite as sharp.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        gpu: &Gpu,
        to: &TextureView,
        format: TextureFormat,
        lay: &Lay,
        glance: [f32; 2],
        veil: f32,
        quick: bool,
    ) {
        if !self.show.iter().any(|s| s.0 == format) {
            let t = std::time::Instant::now();
            self.show.push((format, laying(&gpu.device, &self.layouts[5], &self.show_module, format)));
            self.compiled.push(("show", t.elapsed().as_secs_f32() * 1000.0));
        }
        let linear = format.remove_srgb_suffix() != format
            || matches!(format, TextureFormat::Rgba16Float | TextureFormat::Rgba32Float);
        let ink = INK.map(|x| if linear { ((x + 0.055) / 1.055).powf(2.4) } else { x });
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let mut r = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color { r: ink[0], g: ink[1], b: ink[2], a: 1.0 }),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some(f) = &self.front {
                let (at, step) = lay.in_print(&f.lay, glance);
                let exact = step == [1.0; 2] && at.iter().all(|a| a.fract() == 0.0);
                let w = [
                    at[0],
                    at[1],
                    step[0],
                    step[1],
                    veil,
                    linear as u32 as f32,
                    exact as u32 as f32,
                    quick as u32 as f32,
                ];
                gpu.queue.write_buffer(&self.window, 0, bytemuck::cast_slice(&w));
                r.set_pipeline(&self.show.iter().find(|s| s.0 == format).unwrap().1);
                r.set_bind_group(0, &f.show, &[]);
                r.draw(0..3, 0..1);
            }
        }
        self.submit(gpu, e);
    }
}

/// The program that lays a print under a window of this format.
fn laying(dev: &Device, layout: &BindGroupLayout, module: &ShaderModule, format: TextureFormat) -> RenderPipeline {
    let pl = dev.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    dev.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("show"),
        layout: Some(&pl),
        vertex: VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
/// A square texture with a layer for each of `rows`, read by the programs and never changed.
fn picture(gpu: &Gpu, w: u32, format: TextureFormat, rows: &[&[u8]], bpp: u32) -> TextureView {
    let layers = rows.len() as u32;
    let t = gpu.device.create_texture(&TextureDescriptor {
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
        gpu.queue.write_texture(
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
        dimension: Some(if layers > 1 { TextureViewDimension::D2Array } else { TextureViewDimension::D2 }),
        ..Default::default()
    })
}

/// The rectangle of samples round some points of the room.
fn round(vp: &Mat4, size: (u32, u32), points: impl Iterator<Item = Vec3>) -> Patch {
    let mut r = Patch { from: [i32::MAX; 2], to: [i32::MIN; 2] };
    for p in points {
        let q = *vp * p.extend(1.0);
        let at = [(q.x / q.w * 0.5 + 0.5) * size.0 as f32, (0.5 - q.y / q.w * 0.5) * size.1 as f32];
        for (k, x) in at.into_iter().enumerate() {
            let x = x.clamp(-1e6, 1e6);
            r.from[k] = r.from[k].min(x.floor() as i32);
            r.to[k] = r.to[k].max(x.ceil() as i32);
        }
    }
    r
}
fn corners(lo: Vec3, hi: Vec3) -> impl Iterator<Item = Vec3> {
    (0..8).map(move |k| {
        Vec3::new(
            if k & 1 == 0 { lo.x } else { hi.x },
            if k & 2 == 0 { lo.y } else { hi.y },
            if k & 4 == 0 { lo.z } else { hi.z },
        )
    })
}
/// Where a part can be in the picture. Everywhere if it is large or not known.
fn seen(vp: &Mat4, size: (u32, u32), q: &Part) -> Patch {
    if q.r > 80.0 {
        return Patch { from: [i32::MIN; 2], to: [i32::MAX; 2] };
    }
    round(vp, size, corners(q.at - q.r, q.at + q.r)).wider(2.0)
}
/// The pieces of the picture that these boxes can be in, none touching another.
fn patches(vp: &Mat4, size: (u32, u32), boxes: &[(Vec3, Vec3)]) -> Vec<Patch> {
    let mut all: Vec<Patch> = vec![];
    for (lo, hi) in boxes {
        let mut r = round(vp, size, corners(*lo, *hi)).wider(3.0);
        for k in 0..2 {
            let n = [size.0, size.1][k] as i32;
            (r.from[k], r.to[k]) = (r.from[k].clamp(0, n - 1), r.to[k].clamp(1, n));
        }
        if r.from[0] >= r.to[0] || r.from[1] >= r.to[1] {
            continue; // out of the picture
        }
        while let Some(k) = all.iter().position(|o| o.touches(&r)) {
            let o = all.swap_remove(k);
            for a in 0..2 {
                (r.from[a], r.to[a]) = (r.from[a].min(o.from[a]), r.to[a].max(o.to[a]));
            }
        }
        all.push(r);
    }
    all
}

impl Plates {
    /// How large the picture is that this pass draws.
    fn wide(&self, pass: Pass) -> (u32, u32) {
        match pass {
            Pass::Shadow(_) => (self.lay.quality.shadow(), self.lay.quality.shadow()),
            Pass::Carve => self.samples,
            Pass::Find | Pass::Flood(_) => (self.samples.0.div_ceil(2), self.samples.1.div_ceil(2)),
            Pass::Print => self.lay.print(),
        }
    }
}
impl Press {
    pub fn submit(&mut self, gpu: &Gpu, e: CommandEncoder) {
        let e = e.finish();
        let t = std::time::Instant::now();
        gpu.queue.submit([e]);
        self.submitting += t.elapsed().as_secs_f32() * 1000.0;
    }
}
/// Samples of one map of shadows.
fn map_area(p: &Plates) -> usize {
    let t = p.shadows[0].texture();
    t.width() as usize * t.height() as usize
}
/// Drawn lines shrink with the window, but not below what an eye can follow.
fn width_scale(design: f32) -> f32 {
    (0.74 / design).max(1.0)
}
