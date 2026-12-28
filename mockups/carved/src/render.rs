//! The whole GPU side: deform -> shadow maps -> G-buffer -> lighting -> glass -> post.
use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use glam::{Mat4, Vec3, Vec4, vec3, vec4};
use wgpu::util::DeviceExt;
use wgpu::*;

use crate::mesh::Mesh;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Frame {
    pub view_proj: Mat4,
    pub inv_view_proj: Mat4,
    pub view: Mat4,
    pub cam: Vec4,
    pub res: Vec4,
    pub lamp: Vec4,
    pub lamp_col: Vec4,
    pub lamp_dir: Vec4,
    pub rim: Mat4,
    pub rim_pos: Vec4,
    pub rim_col: Vec4,
    pub amb: Vec4,
    pub pool: Vec4,
    pub pool_col: Vec4,
    pub post: Vec4,
    pub eyes: [Vec4; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SV {
    pos: [f32; 3],
    nrm: u32,
    col: u32,
    par: u32,
    bones: u32,
    wgts: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Job {
    first: u32,
    count: u32,
    shapes: u32,
    weight_base: u32,
    morphed: u32,
    pad: [u32; 3],
}

/// A mesh plus how it takes part in the frame.
#[derive(Clone)]
pub struct Part {
    pub mesh: Mesh,
    pub weight_base: u32,
    pub cast: bool,
    pub glass: bool,
}

struct Range {
    first: u32,
    count: u32,
    cast: bool,
    glass: bool,
    /// a sphere round the vertices each bone moves, for skipping whole parts
    bounds: Vec<(usize, Vec3, f32)>,
}

/// Can any of this part's spheres fall inside the 90 degree pyramid that looks along `ma`?
fn sees(r: &Range, bones: &[Mat4], light: Vec3, (cx, cy, ma): (Vec3, Vec3, Vec3)) -> bool {
    r.bounds.iter().any(|(b, c, rad)| {
        let m = &bones[*b];
        let p = m.transform_point3(*c) - light;
        let k = rad * m.x_axis.truncate().length() * 1.5;
        let z = p.dot(ma);
        z > -k && p.dot(cx).abs() < z.max(0.0) + k && p.dot(cy).abs() < z.max(0.0) + k
    })
}

fn snorm(x: f32) -> u32 {
    ((x.clamp(-1.0, 1.0) * 32767.0).round() as i32 as u32) & 0xffff
}
pub fn oct(n: Vec3) -> u32 {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-9);
    let (mut x, mut y) = (n.x, n.y);
    if n.z < 0.0 {
        let (a, b) = (x, y);
        x = (1.0 - b.abs()) * if a >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - a.abs()) * if b >= 0.0 { 1.0 } else { -1.0 };
    }
    snorm(x) | snorm(y) << 16
}
fn un8(v: [f32; 4]) -> u32 {
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    f(v[0]) | f(v[1]) << 8 | f(v[2]) << 16 | f(v[3]) << 24
}

pub struct Gpu {
    dev: Device,
    queue: Queue,
    pub info: String,
}
pub struct Scene {
    svb: Buffer,
    dvb: Buffer,
    ib: Buffer,
    jobs: Vec<(Buffer, u32, Buffer)>,
    morph_bytes: usize,
    ranges: Vec<Range>,
    pub tris: usize,
    pub verts: usize,
    decal: TextureView,
}

pub struct Shot<'a> {
    pub w: u32,
    pub h: u32,
    pub samples: u32,
    pub frame: Frame,
    pub proj: Mat4,
    pub bones: &'a [Mat4],
    pub weights: &'a [f32],
    /// premultiplied rgba8 overlay, w*h
    pub text: Option<&'a [u8]>,
}

const CUBE: u32 = 1536;
const RIM: u32 = 1536;
const HDR: TextureFormat = TextureFormat::Rgba16Float;
const DEP: TextureFormat = TextureFormat::Depth32Float;

impl Scene {
    pub fn morph_mb(&self) -> usize {
        self.morph_bytes >> 20
    }
}

impl Gpu {
    pub fn new() -> Gpu {
        let inst = Instance::new(InstanceDescriptor::new_without_display_handle());
        let ad = pollster::block_on(inst.request_adapter(&RequestAdapterOptions::default())).expect("no adapter");
        let info = format!("{} ({:?})", ad.get_info().name, ad.get_info().backend);
        let limits = Limits { max_storage_buffer_binding_size: ad.limits().max_storage_buffer_binding_size.min(1 << 30), max_buffer_size: ad.limits().max_buffer_size.min(1 << 30), ..Default::default() };
        let (dev, queue) = pollster::block_on(ad.request_device(&DeviceDescriptor { required_limits: limits, ..Default::default() })).expect("no device");
        Gpu { dev, queue, info }
    }

    /// With TIMES=1 in the environment, finishes what was recorded so far and notes how long it took.
    fn mark(&self, enc: &mut CommandEncoder, t: &mut std::time::Instant, name: &str) {
        if std::env::var_os("TIMES").is_none() {
            return;
        }
        let done = std::mem::replace(enc, self.dev.create_command_encoder(&Default::default()));
        *t = std::time::Instant::now();
        self.queue.submit([done.finish()]);
        self.dev.poll(PollType::wait_indefinitely()).expect("poll");
        eprintln!("  {name}: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    }

    pub fn upload(&self, parts: &[Part], decal: (&[u8], u32, u32)) -> Scene {
        let mut sv: Vec<SV> = vec![];
        let mut dv: Vec<[u32; 4]> = vec![];
        let mut ib: Vec<u32> = vec![];
        let mut morph_bytes = 0;
        let mut jobs = vec![];
        let mut ranges = vec![];
        for p in parts {
            let first = sv.len() as u32;
            // vertices that any morph touches go first, so the shader and the buffers skip the rest
            let n = p.mesh.v.len();
            let hit = |i: usize| p.mesh.morphs.iter().any(|s| s[i].0.length_squared() > 1e-8);
            let mut order: Vec<usize> = (0..n).filter(|i| hit(*i)).collect();
            let morphed = order.len();
            order.extend((0..n).filter(|i| !hit(*i)));
            let mut at = vec![0u32; n];
            for (new, old) in order.iter().enumerate() {
                at[*old] = new as u32;
            }
            for v in order.iter().map(|i| &p.mesh.v[*i]) {
                let c = v.col.max(Vec3::ZERO).min(Vec3::ONE);
                let c = if matches!(v.mat, 12 | 4 | 20) { c } else { vec3(c.x.sqrt(), c.y.sqrt(), c.z.sqrt()) };
                let wsum: f32 = v.wgt.iter().sum::<f32>().max(1e-6);
                sv.push(SV {
                    pos: v.pos.to_array(),
                    nrm: oct(v.nrm),
                    col: un8([c.x, c.y, c.z, v.stub]),
                    par: un8([v.ao, v.wear, v.rough, v.mat as f32 / 255.0]),
                    bones: u32::from_le_bytes(v.bone),
                    wgts: un8(v.wgt.map(|w| w / wsum)),
                });
                dv.push([v.pos.x.to_bits(), v.pos.y.to_bits(), v.pos.z.to_bits(), oct(v.nrm)]);
            }
            let mut mo: Vec<u32> = vec![];
            for s in &p.mesh.morphs {
                for (d, n) in order[..morphed].iter().map(|i| &s[*i]) {
                    let (d, n) = (*d / 8.0, *n / 2.0);
                    mo.extend([snorm(d.x) | snorm(d.y) << 16, snorm(d.z) | snorm(n.x) << 16, snorm(n.y) | snorm(n.z) << 16]);
                }
            }
            if mo.is_empty() {
                mo.push(0);
            }
            morph_bytes += mo.len() * 4;
            let job = Job { first, count: n as u32, shapes: p.mesh.morphs.len() as u32, weight_base: p.weight_base, morphed: morphed as u32, pad: [0; 3] };
            jobs.push((
                self.dev.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytes_of(&job), usage: BufferUsages::UNIFORM }),
                job.count,
                self.dev.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: cast_slice(&mo), usage: BufferUsages::STORAGE }),
            ));
            let mut boxes = std::collections::BTreeMap::<usize, (Vec3, Vec3)>::new();
            for v in &p.mesh.v {
                for (b, w) in v.bone.iter().zip(v.wgt) {
                    if w > 0.0 {
                        let e = boxes.entry(*b as usize).or_insert((v.pos, v.pos));
                        *e = (e.0.min(v.pos), e.1.max(v.pos));
                    }
                }
            }
            // room for what the morph targets add
            let pad = if morphed > 0 { 3.0 } else { 0.0 };
            let bounds = boxes.into_iter().map(|(b, (lo, hi))| (b, (lo + hi) * 0.5, (hi - lo).length() * 0.5 + pad)).collect();
            ranges.push(Range { bounds, first: ib.len() as u32, count: p.mesh.idx.len() as u32, cast: p.cast, glass: p.glass });
            ib.extend(p.mesh.idx.iter().map(|i| at[*i as usize] + first));
        }
        let mk = |c: &[u8], u| self.dev.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: c, usage: u });
        let tex = self.dev.create_texture_with_data(
            &self.queue,
            &TextureDescriptor { label: None, size: Extent3d { width: decal.1, height: decal.2, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rgba8Unorm, usage: TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None },
            Default::default(),
            decal.0,
        );
        Scene {
            verts: sv.len(),
            tris: ib.len() / 3,
            svb: mk(cast_slice(&sv), BufferUsages::STORAGE | BufferUsages::VERTEX),
            dvb: mk(cast_slice(&dv), BufferUsages::STORAGE | BufferUsages::VERTEX),
            ib: mk(cast_slice(&ib), BufferUsages::INDEX),
            morph_bytes,
            jobs,
            ranges,
            decal: tex.create_view(&Default::default()),
        }
    }

    fn module(&self, src: &str) -> ShaderModule {
        self.dev.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(format!("{}\n{}", include_str!("common.wgsl"), src).into()) })
    }
    fn tex(&self, w: u32, h: u32, layers: u32, f: TextureFormat) -> Texture {
        self.dev.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d { width: w, height: h, depth_or_array_layers: layers },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: f,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
    fn geo_pipe(&self, m: &ShaderModule, vs: &str, fs: Option<&str>, targets: &[Option<ColorTargetState>], depth_write: bool, bias: i32, cull: Option<Face>, bufs: &[Option<VertexBufferLayout>]) -> RenderPipeline {
        self.dev.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: bufs },
            primitive: PrimitiveState { cull_mode: cull, ..Default::default() },
            depth_stencil: Some(DepthStencilState { format: DEP, depth_write_enabled: Some(depth_write), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: DepthBiasState { constant: bias, slope_scale: if bias != 0 { 1.5 } else { 0.0 }, clamp: 0.0 } }),
            multisample: Default::default(),
            fragment: fs.map(|f| FragmentState { module: m, entry_point: Some(f), compilation_options: Default::default(), targets }),
            multiview_mask: None,
            cache: None,
        })
    }
    fn screen_pipe(&self, m: &ShaderModule, fs: &str, f: TextureFormat, blend: Option<BlendState>) -> RenderPipeline {
        self.dev.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: f, blend, write_mask: ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        })
    }
    fn bind(&self, p: &BindGroupLayout, e: &[(u32, BindingResource)]) -> BindGroup {
        let entries: Vec<_> = e.iter().map(|(b, r)| BindGroupEntry { binding: *b, resource: r.clone() }).collect();
        self.dev.create_bind_group(&BindGroupDescriptor { label: None, layout: p, entries: &entries })
    }

    pub fn render(&self, scene: &Scene, shot: &Shot) -> Vec<u8> {
        let d = &self.dev;
        let (w, h) = (shot.w, shot.h);
        // ---- pipelines (created per shot here; once at start-up in a game) ----
        let mdef = self.module(include_str!("deform.wgsl"));
        let mgeo = self.module(include_str!("geometry.wgsl"));
        let mlit = self.module(include_str!("light.wgsl"));
        let mgls = self.module(include_str!("glass.wgsl"));
        let mpost = self.module(include_str!("post.wgsl"));
        let pdef = d.create_compute_pipeline(&ComputePipelineDescriptor { label: None, layout: None, module: &mdef, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let a0 = [VertexAttribute { format: VertexFormat::Float32x3, offset: 0, shader_location: 0 }, VertexAttribute { format: VertexFormat::Snorm16x2, offset: 12, shader_location: 1 }];
        let a1 = [
            VertexAttribute { format: VertexFormat::Float32x3, offset: 0, shader_location: 2 },
            VertexAttribute { format: VertexFormat::Snorm16x2, offset: 12, shader_location: 3 },
            VertexAttribute { format: VertexFormat::Unorm8x4, offset: 16, shader_location: 4 },
            VertexAttribute { format: VertexFormat::Unorm8x4, offset: 20, shader_location: 5 },
        ];
        let bufs = [Some(VertexBufferLayout { array_stride: 16, step_mode: VertexStepMode::Vertex, attributes: &a0 }), Some(VertexBufferLayout { array_stride: 32, step_mode: VertexStepMode::Vertex, attributes: &a1 })];
        let ct = |f| Some(ColorTargetState { format: f, blend: None, write_mask: ColorWrites::ALL });
        let pgeo = self.geo_pipe(&mgeo, "vs", Some("fs"), &[ct(TextureFormat::Rgba8Unorm), ct(HDR), ct(TextureFormat::Rgba8Unorm)], true, 0, None, &bufs);
        let pshd = {
            let l0 = pgeo.get_bind_group_layout(0);
            let l1 = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] });
            let _ = l0;
            let lay = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[None, Some(&l1)], immediate_size: 0 });
            (
                d.create_render_pipeline(&RenderPipelineDescriptor {
                    label: None,
                    layout: Some(&lay),
                    vertex: VertexState { module: &mgeo, entry_point: Some("vs_shadow"), compilation_options: Default::default(), buffers: &bufs[..1] },
                    primitive: PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: Some(DepthStencilState { format: DEP, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::Less), stencil: Default::default(), bias: DepthBiasState { constant: 2, slope_scale: 1.0, clamp: 0.0 } }),
                    multisample: Default::default(),
                    fragment: None,
                    multiview_mask: None,
                    cache: None,
                }),
                l1,
            )
        };
        let plit = self.screen_pipe(&mlit, "fs", HDR, None);
        let pgls = self.geo_pipe(&mgls, "vs", Some("fs"), &[ct(HDR)], false, 0, None, &bufs);
        let add = BlendState { color: BlendComponent { src_factor: BlendFactor::Constant, dst_factor: BlendFactor::One, operation: BlendOperation::Add }, alpha: BlendComponent::REPLACE };
        let pacc = self.screen_pipe(&mpost, "fs_copy", HDR, Some(add));
        let pdof = self.screen_pipe(&mpost, "fs_dof", HDR, None);
        let pbri = self.screen_pipe(&mpost, "fs_bright", HDR, None);
        let pbx = self.screen_pipe(&mpost, "fs_bx", HDR, None);
        let pby = self.screen_pipe(&mpost, "fs_by", HDR, None);
        let pfin = self.screen_pipe(&mpost, "fs_final", TextureFormat::Rgba8Unorm, None);

        // ---- resources ----
        let cube = self.tex(CUBE, CUBE, 6, DEP);
        let rim = self.tex(RIM, RIM, 1, DEP);
        let galb = self.tex(w, h, 1, TextureFormat::Rgba8Unorm);
        let gnrm = self.tex(w, h, 1, HDR);
        let gext = self.tex(w, h, 1, TextureFormat::Rgba8Unorm);
        let gdep = self.tex(w, h, 1, DEP);
        let lit = self.tex(w, h, 1, HDR);
        let lit2 = self.tex(w, h, 1, HDR);
        let acc = self.tex(w, h, 1, HDR);
        let dof = self.tex(w, h, 1, HDR);
        let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
        let b0 = self.tex(bw, bh, 1, HDR);
        let b1 = self.tex(bw, bh, 1, HDR);
        let out = self.tex(w, h, 1, TextureFormat::Rgba8Unorm);
        let txt = self.tex(w, h, 1, TextureFormat::Rgba8Unorm);
        let blank;
        let tdata = match shot.text {
            Some(t) => t,
            None => {
                blank = vec![0u8; (w * h * 4) as usize];
                &blank
            }
        };
        self.queue.write_texture(txt.as_image_copy(), tdata, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let vw = |t: &Texture| t.create_view(&Default::default());
        let ubuf = d.create_buffer(&BufferDescriptor { label: None, size: size_of::<Frame>() as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let smp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        let pnt = d.create_sampler(&SamplerDescriptor::default());
        let cmp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() });
        let mk = |c: &[u8]| d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: c, usage: BufferUsages::STORAGE });
        let bones = mk(cast_slice(shot.bones));
        let weights = mk(cast_slice(shot.weights));

        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_compute_pass(&Default::default());
            p.set_pipeline(&pdef);
            for (j, n, mo) in &scene.jobs {
                let g = self.bind(
                    &pdef.get_bind_group_layout(0),
                    &[(0, scene.svb.as_entire_binding()), (1, scene.dvb.as_entire_binding()), (2, bones.as_entire_binding()), (3, mo.as_entire_binding()), (4, weights.as_entire_binding()), (5, j.as_entire_binding())],
                );
                p.set_bind_group(0, &g, &[]);
                let groups = n.div_ceil(64);
                let y = groups.div_ceil(60000);
                p.dispatch_workgroups(groups.div_ceil(y), y, 1);
            }
        }
        let mut tm = std::time::Instant::now();
        self.mark(&mut enc, &mut tm, "deform");
        // ---- shadow maps ----
        let mut faces: Vec<(TextureView, Mat4, Option<(Vec3, Vec3, Vec3)>)> = vec![];
        let mut drawn = 0;
        let (zn, zf) = (0.03f32, 8.0f32);
        let (za, zb) = (zf / (zf - zn), -zf * zn / (zf - zn));
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        for (k, (cx, cy, ma)) in [(-z, y, x), (z, y, -x), (x, -z, y), (x, z, -y), (x, y, z), (-x, y, -z)].into_iter().enumerate() {
            let rows = [cx.extend(0.0), cy.extend(0.0), (ma * za).extend(zb), ma.extend(0.0)];
            let m = Mat4::from_cols(rows[0], rows[1], rows[2], rows[3]).transpose() * Mat4::from_translation(-shot.frame.lamp.truncate());
            faces.push((cube.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: k as u32, array_layer_count: Some(1), ..Default::default() }), m, Some((cx, cy, ma))));
        }
        faces.push((vw(&rim), shot.frame.rim, None));
        for (view, m, axes) in &faces {
            let ub = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytes_of(m), usage: BufferUsages::UNIFORM });
            let g = self.bind(&pshd.1, &[(0, ub.as_entire_binding())]);
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_pipeline(&pshd.0);
            p.set_bind_group(1, &g, &[]);
            p.set_vertex_buffer(0, scene.dvb.slice(..));
            p.set_index_buffer(scene.ib.slice(..), IndexFormat::Uint32);
            for r in scene.ranges.iter().filter(|r| r.cast && axes.is_none_or(|a| sees(r, shot.bones, shot.frame.lamp.truncate(), a))) {
                drawn += r.count / 3;
                p.draw_indexed(r.first..r.first + r.count, 0, 0..1);
            }
        }
        self.mark(&mut enc, &mut tm, "shadow maps");
        if std::env::var_os("TIMES").is_some() {
            eprintln!("  ({drawn} shadow triangles)");
        }
        self.queue.submit([enc.finish()]);

        // ---- subframes ----
        let ub = ubuf.as_entire_binding();
        let (valb, vnrm, vext, vdep, vlit, vlit2, vacc, vdof) = (vw(&galb), vw(&gnrm), vw(&gext), vw(&gdep), vw(&lit), vw(&lit2), vw(&acc), vw(&dof));
        let (vb0, vb1, vout, vtxt) = (vw(&b0), vw(&b1), vw(&out), vw(&txt));
        let vcube = cube.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
        let t = |v| BindingResource::TextureView(v);
        let s = |v| BindingResource::Sampler(v);
        let bgeo = self.bind(&pgeo.get_bind_group_layout(0), &[(0, ub.clone()), (1, t(&scene.decal)), (2, s(&smp))]);
        let vrim = vw(&rim);
        let blit = self.bind(&plit.get_bind_group_layout(0), &[(0, ub.clone()), (1, t(&valb)), (2, t(&vnrm)), (3, t(&vext)), (4, t(&vdep)), (5, t(&vcube)), (6, t(&vrim)), (7, s(&cmp))]);
        let _ = &pnt;
        let bgls = self.bind(&pgls.get_bind_group_layout(0), &[(0, ub.clone()), (1, t(&vlit2)), (2, s(&smp))]);
        let bacc = self.bind(&pacc.get_bind_group_layout(0), &[(1, t(&vlit))]);
        fn color<'a>(v: &'a TextureView, load: LoadOp<Color>) -> Option<RenderPassColorAttachment<'a>> {
            Some(RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })
        }
        let clear = LoadOp::Clear(Color::TRANSPARENT);
        for k in 0..shot.samples {
            let mut f = shot.frame;
            let halton = |mut i: u32, b: u32| {
                let (mut r, mut q) = (0.0, 1.0f32);
                while i > 0 {
                    q /= b as f32;
                    r += q * (i % b) as f32;
                    i /= b;
                }
                r
            };
            let j = if shot.samples > 1 { ((halton(k + 1, 2) - 0.5) * 1.1, (halton(k + 1, 3) - 0.5) * 1.1) } else { (0.0, 0.0) };
            let jm = Mat4::from_translation(vec3(j.0 * 2.0 / w as f32, j.1 * 2.0 / h as f32, 0.0));
            f.view_proj = jm * shot.proj * f.view;
            f.inv_view_proj = f.view_proj.inverse();
            f.cam.w = k as f32;
            self.queue.write_buffer(&ubuf, 0, bytes_of(&f));
            let mut enc = d.create_command_encoder(&Default::default());
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[color(&valb, clear), color(&vnrm, clear), color(&vext, clear)],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &vdep, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }),
                    ..Default::default()
                });
                p.set_pipeline(&pgeo);
                p.set_bind_group(0, &bgeo, &[]);
                p.set_vertex_buffer(0, scene.dvb.slice(..));
                p.set_vertex_buffer(1, scene.svb.slice(..));
                p.set_index_buffer(scene.ib.slice(..), IndexFormat::Uint32);
                for r in scene.ranges.iter().filter(|r| !r.glass) {
                    p.draw_indexed(r.first..r.first + r.count, 0, 0..1);
                }
            }
            self.mark(&mut enc, &mut tm, "g-buffer");
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[color(&vlit, clear)], ..Default::default() });
                p.set_pipeline(&plit);
                p.set_bind_group(0, &blit, &[]);
                p.draw(0..3, 0..1);
            }
            self.mark(&mut enc, &mut tm, "lighting");
            enc.copy_texture_to_texture(lit.as_image_copy(), lit2.as_image_copy(), lit.size());
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[color(&vlit, LoadOp::Load)],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &vdep, depth_ops: Some(Operations { load: LoadOp::Load, store: StoreOp::Store }), stencil_ops: None }),
                    ..Default::default()
                });
                p.set_pipeline(&pgls);
                p.set_bind_group(0, &bgls, &[]);
                p.set_vertex_buffer(0, scene.dvb.slice(..));
                p.set_vertex_buffer(1, scene.svb.slice(..));
                p.set_index_buffer(scene.ib.slice(..), IndexFormat::Uint32);
                for r in scene.ranges.iter().filter(|r| r.glass) {
                    p.draw_indexed(r.first..r.first + r.count, 0, 0..1);
                }
            }
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[color(&vacc, if k == 0 { clear } else { LoadOp::Load })], ..Default::default() });
                p.set_pipeline(&pacc);
                let q = 1.0 / shot.samples as f64;
                p.set_blend_constant(Color { r: q, g: q, b: q, a: 1.0 });
                p.set_bind_group(0, &bacc, &[]);
                p.draw(0..3, 0..1);
            }
            self.queue.submit([enc.finish()]);
        }
        // ---- post ----
        let mut enc = d.create_command_encoder(&Default::default());
        let pass = |enc: &mut CommandEncoder, p: &RenderPipeline, dst: &TextureView, e: &[(u32, BindingResource)]| {
            let g = self.bind(&p.get_bind_group_layout(0), e);
            let mut r = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[color(dst, clear)], ..Default::default() });
            r.set_pipeline(p);
            r.set_bind_group(0, &g, &[]);
            r.draw(0..3, 0..1);
        };
        pass(&mut enc, &pdof, &vdof, &[(0, ub.clone()), (1, t(&vacc)), (4, t(&vdep))]);
        self.mark(&mut enc, &mut tm, "glass, resolve, depth of field");
        pass(&mut enc, &pbri, &vb0, &[(0, ub.clone()), (1, t(&vdof)), (3, s(&smp))]);
        for _ in 0..2 {
            pass(&mut enc, &pbx, &vb1, &[(1, t(&vb0)), (3, s(&smp))]);
            pass(&mut enc, &pby, &vb0, &[(1, t(&vb1)), (3, s(&smp))]);
        }
        pass(&mut enc, &pfin, &vout, &[(0, ub.clone()), (1, t(&vdof)), (2, t(&vb0)), (3, s(&smp)), (5, t(&vtxt))]);
        self.mark(&mut enc, &mut tm, "bloom and grade");
        let row = (w * 4).next_multiple_of(256);
        let rb = d.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
        enc.copy_texture_to_buffer(out.as_image_copy(), TexelCopyBufferInfo { buffer: &rb, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } }, out.size());
        self.queue.submit([enc.finish()]);
        rb.map_async(MapMode::Read, .., |r| r.expect("map"));
        d.poll(PollType::wait_indefinitely()).expect("poll");
        let data = rb.get_mapped_range(..).expect("range");
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            px.extend_from_slice(&data[y * row as usize..y * row as usize + w as usize * 4]);
        }
        px
    }
}

pub fn save_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let f = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    e.write_header().unwrap().write_image_data(&rgb).unwrap();
}

pub fn spot(pos: Vec3, target: Vec3, fov_deg: f32, near: f32, far: f32) -> Mat4 {
    perspective(fov_deg.to_radians(), 1.0, near, far) * look_at(pos, target)
}

/// Right-handed view matrix, camera looking down -z.
pub fn look_at(eye: Vec3, at: Vec3) -> Mat4 {
    let f = (at - eye).normalize();
    let r = f.cross(Vec3::Y).normalize();
    let u = r.cross(f);
    Mat4::from_cols(vec4(r.x, u.x, -f.x, 0.0), vec4(r.y, u.y, -f.y, 0.0), vec4(r.z, u.z, -f.z, 0.0), vec4(-r.dot(eye), -u.dot(eye), f.dot(eye), 1.0))
}
/// Perspective with depth 0..1.
pub fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let g = 1.0 / (fovy * 0.5).tan();
    let r = far / (near - far);
    Mat4::from_cols(vec4(g / aspect, 0.0, 0.0, 0.0), vec4(0.0, g, 0.0, 0.0), vec4(0.0, 0.0, r, -1.0), vec4(0.0, 0.0, r * near, 0.0))
}
