//! wgpu: two shadow maps, a light pass and the filter that turns it into painted
//! shapes, one multisampled paint pass, one full-screen paper pass.
use crate::mesh::{Mesh, Vertex};
use crate::pal;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::*;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    vp: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    shadow: [[[f32; 4]; 4]; 2],
    eye: [f32; 4],
    /// Key light per group: prisoner, inspector, things.
    lamp: [[f32; 4]; 3],
    fill: [f32; 4],
    /// Width, height, pixels per 1080 lines, debug mode.
    screen: [f32; 4],
    /// Seed, sheet flag.
    misc: [f32; 4],
    mats: [[[f32; 4]; 6]; pal::COUNT],
}

pub struct View {
    pub proj: Mat4,
    pub view: Mat4,
    pub eye: Vec3,
    pub lamp: [Vec3; 3],
    /// What each shadow map looks at.
    pub aim: [Vec3; 2],
    pub fill: Vec3,
    pub debug: f32,
    pub sheet: f32,
    /// How wide the lamp's cone opens on the wall.
    pub cone: f32,
    /// Pixels that count as one pixel of a 1080-line picture.
    pub px: f32,
    pub text: Option<(Vec<u8>, u32, u32)>,
}

pub struct Gpu {
    device: Device,
    queue: Queue,
    shadow: RenderPipeline,
    paint: RenderPipeline,
    /// Light value, part and distance of every form; then the shapes cut from it.
    tone: RenderPipeline,
    filter: RenderPipeline,
    post: RenderPipeline,
    bgl0: BindGroupLayout,
    bgl_post: BindGroupLayout,
    bgl_tone: BindGroupLayout,
    bgl_filter: BindGroupLayout,
    noise: TextureView,
    lin: Sampler,
    cmp: Sampler,
    pub adapter: String,
}
const SM: u32 = 2048;
const FMT: TextureFormat = TextureFormat::Rgba8Unorm;
const TONE: TextureFormat = TextureFormat::Rgba16Float;

/// One tiling 512 x 512 sheet of brush marks: r = bristles (long in x),
/// g = blotches, b = paper grain, a = soft wobble.
fn noise_sheet() -> Vec<u8> {
    const N: usize = 512;
    let hash = |x: i32, y: i32, s: i32| {
        let mut h = (x.wrapping_mul(374761393)) ^ (y.wrapping_mul(668265263)) ^ s.wrapping_mul(1274126177);
        h = (h ^ (h as u32 >> 13) as i32).wrapping_mul(1274126177);
        ((h ^ (h as u32 >> 16) as i32) as u32 & 0xffff) as f32 / 65535.0
    };
    let vn = |x: f32, y: f32, px: i32, py: i32, s: i32| {
        let (fx, fy) = (x * px as f32, y * py as f32);
        let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
        let sm = |t: f32| t * t * (3.0 - 2.0 * t);
        let (u, v) = (sm(fx - ix as f32), sm(fy - iy as f32));
        let h = |a: i32, b: i32| hash((ix + a).rem_euclid(px), (iy + b).rem_euclid(py), s);
        let a = h(0, 0) + (h(1, 0) - h(0, 0)) * u;
        let b = h(0, 1) + (h(1, 1) - h(0, 1)) * u;
        a + (b - a) * v
    };
    let st = |v: f32, k: f32| (((v - 0.5) * k + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    let mut o = Vec::with_capacity(N * N * 4);
    for j in 0..N {
        for i in 0..N {
            let (x, y) = (i as f32 / N as f32, j as f32 / N as f32);
            let br = vn(x, y, 5, 90, 1) * 0.45 + vn(x, y, 9, 190, 2) * 0.35 + vn(x, y, 17, 60, 3) * 0.2;
            let bl = vn(x, y, 5, 5, 4) * 0.5 + vn(x, y, 11, 11, 5) * 0.3 + vn(x, y, 29, 29, 6) * 0.2;
            let gr = vn(x, y, 256, 256, 7) * 0.5 + vn(x, y, 130, 130, 8) * 0.3 + hash(i as i32, j as i32, 9) * 0.2;
            let wo = vn(x, y, 14, 14, 10) * 0.65 + vn(x, y, 37, 37, 11) * 0.35;
            o.extend([st(br, 1.7), st(bl, 1.7), st(gr, 1.6), st(wo, 1.5)]);
        }
    }
    o
}

impl Gpu {
    pub fn new() -> Gpu {
        let inst = Instance::new(InstanceDescriptor::new_without_display_handle());
        let ad = pollster::block_on(inst.request_adapter(&RequestAdapterOptions::default())).expect("no adapter");
        let adapter = format!("{} ({:?})", ad.get_info().name, ad.get_info().backend);
        let (device, queue) = pollster::block_on(ad.request_device(&DeviceDescriptor::default())).expect("no device");
        let scope = device.push_error_scope(ErrorFilter::Validation);
        let sh = device.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(include_str!("paint.wgsl").into()) });
        if let Some(e) = pollster::block_on(scope.pop()) {
            for m in pollster::block_on(sh.get_compilation_info()).messages { eprintln!("{:?} {}", m.location.map(|l| (l.line_number, l.line_position)), m.message); }
            panic!("{e}");
        }
        let tex = |b: u32, st: TextureSampleType, dim: TextureViewDimension| BindGroupLayoutEntry {
            binding: b, visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture { sample_type: st, view_dimension: dim, multisampled: false }, count: None,
        };
        let smp = |b: u32, t: SamplerBindingType| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(t), count: None };
        let ubo = BindGroupLayoutEntry {
            binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None,
        };
        let flt = TextureSampleType::Float { filterable: true };
        let bgl_s = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[ubo] });
        let bgl0 = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[
            ubo, tex(1, flt, TextureViewDimension::D2), smp(2, SamplerBindingType::Filtering),
            tex(3, TextureSampleType::Depth, TextureViewDimension::D2Array), smp(4, SamplerBindingType::Comparison),
            tex(7, flt, TextureViewDimension::D2),
        ] });
        let bgl_tone = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[
            ubo, tex(1, flt, TextureViewDimension::D2), smp(2, SamplerBindingType::Filtering),
            tex(3, TextureSampleType::Depth, TextureViewDimension::D2Array), smp(4, SamplerBindingType::Comparison),
        ] });
        let bgl_filter = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[
            ubo, tex(1, flt, TextureViewDimension::D2), smp(2, SamplerBindingType::Filtering), tex(8, flt, TextureViewDimension::D2),
        ] });
        let bgl_post = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[
            ubo, tex(1, flt, TextureViewDimension::D2), smp(2, SamplerBindingType::Filtering),
            tex(5, flt, TextureViewDimension::D2), tex(6, flt, TextureViewDimension::D2),
        ] });
        let vb = VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64, step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Float32, 4 => Float32x3, 5 => Float32, 6 => Float32x4, 7 => Float32, 8 => Float32x4],
        };
        let pipe = |vs: &str, fs: Option<&str>, bgl: &BindGroupLayout, mesh: bool, depth: bool, msaa: u32, format: TextureFormat| {
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(bgl)], immediate_size: 0 });
            let targets = [Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })];
            let bufs = [Some(vb.clone())];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs), layout: Some(&layout),
                vertex: VertexState { module: &sh, entry_point: Some(vs), buffers: if mesh { &bufs } else { &[] }, compilation_options: Default::default() },
                primitive: PrimitiveState::default(),
                depth_stencil: depth.then(|| DepthStencilState {
                    format: TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::Less),
                    stencil: Default::default(), bias: DepthBiasState { constant: if fs.is_none() { 2 } else { 0 }, slope_scale: if fs.is_none() { 2.0 } else { 0.0 }, clamp: 0.0 },
                }),
                multisample: MultisampleState { count: msaa, ..Default::default() },
                fragment: fs.map(|f| FragmentState { module: &sh, entry_point: Some(f), targets: &targets, compilation_options: Default::default() }),
                multiview_mask: None, cache: None,
            })
        };
        let shadow0 = pipe("vs_shadow", None, &bgl_s, true, true, 1, FMT);
        let tone = pipe("vs_paint", Some("fs_tone"), &bgl_tone, true, true, 1, TONE);
        let filter = pipe("vs_full", Some("fs_filter"), &bgl_filter, false, false, 1, FMT);
        let paint = pipe("vs_paint", Some("fs_paint"), &bgl0, true, true, 4, FMT);
        let post = pipe("vs_full", Some("fs_post"), &bgl_post, false, false, 1, FMT);
        let nt = device.create_texture_with_data(&queue, &TextureDescriptor {
            label: None, size: Extent3d { width: 512, height: 512, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: TextureDimension::D2, format: FMT, usage: TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None,
        }, Default::default(), &noise_sheet());
        let lin = device.create_sampler(&SamplerDescriptor { address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        let cmp = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() });
        Gpu { noise: nt.create_view(&Default::default()), device, queue, shadow: shadow0, paint, tone, filter, post, bgl0, bgl_post, bgl_tone, bgl_filter, lin, cmp, adapter }
    }

    /// Render `cast` (what throws shadows, per character) and `all`. Returns RGBA8.
    pub fn render(&self, w: u32, h: u32, v: &View, cast: [&Mesh; 2], all: &Mesh) -> Vec<u8> {
        let d = &self.device;
        let mut mats = [[[0f32; 4]; 6]; pal::COUNT];
        for (o, m) in mats.iter_mut().zip(pal::mats()) {
            for k in 0..5 { o[k] = pal::rgb(m.c[k]).into(); }
            o[5] = [m.group, 0.0, 0.0, 0.0];
        }
        let sm = |i: usize| {
            let l = v.lamp[i];
            let dist = (v.aim[i] - l).length();
            Mat4::perspective_rh(1.75, 1.0, (dist * 0.12).max(2.0), dist * 4.0) * Mat4::look_at_rh(l, v.aim[i], Vec3::Y)
        };
        let g4 = |p: Vec3| p.extend(1.0).into();
        let g = Globals {
            vp: (v.proj * v.view).to_cols_array_2d(), view: v.view.to_cols_array_2d(),
            shadow: [sm(0).to_cols_array_2d(), sm(1).to_cols_array_2d()],
            eye: g4(v.eye), lamp: v.lamp.map(g4), fill: v.fill.normalize().extend(0.0).into(),
            screen: [w as f32, h as f32, v.px, v.debug], misc: [0.0, v.sheet, v.cone, 0.0], mats,
        };
        let ub = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&g), usage: BufferUsages::UNIFORM });
        let bufs = |m: &Mesh| {
            let e = [Vertex::zeroed()];
            let vb = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(if m.v.is_empty() { &e } else { &m.v }), usage: BufferUsages::VERTEX });
            let ib = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(if m.i.is_empty() { &[0u32, 0, 0] } else { &m.i }), usage: BufferUsages::INDEX });
            (vb, ib, m.i.len() as u32)
        };
        let tex = |w: u32, h: u32, layers: u32, s: u32, f: TextureFormat, u: TextureUsages| d.create_texture(&TextureDescriptor {
            label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: layers }, mip_level_count: 1, sample_count: s,
            dimension: TextureDimension::D2, format: f, usage: u, view_formats: &[], texture_binding_view_dimension: None,
        });
        let ra = TextureUsages::RENDER_ATTACHMENT;
        let tb = TextureUsages::TEXTURE_BINDING;
        let sm_t = tex(SM, SM, 2, 1, TextureFormat::Depth32Float, ra | tb);
        let ms = tex(w, h, 1, 4, FMT, ra).create_view(&Default::default());
        let dp = tex(w, h, 1, 4, TextureFormat::Depth32Float, ra).create_view(&Default::default());
        let light = tex(w, h, 1, 1, TONE, ra | tb).create_view(&Default::default());
        let ldp = tex(w, h, 1, 1, TextureFormat::Depth32Float, ra).create_view(&Default::default());
        let shapes = tex(w, h, 1, 1, FMT, ra | tb).create_view(&Default::default());
        let flat = tex(w, h, 1, 1, FMT, ra | tb).create_view(&Default::default());
        let out = tex(w, h, 1, 1, FMT, ra | TextureUsages::COPY_SRC);
        let outv = out.create_view(&Default::default());
        let smv = sm_t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
        let (td, tw, th) = v.text.clone().unwrap_or((vec![0; 4], 1, 1));
        let tt = d.create_texture_with_data(&self.queue, &TextureDescriptor {
            label: None, size: Extent3d { width: tw, height: th, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: TextureDimension::D2, format: FMT, usage: tb, view_formats: &[], texture_binding_view_dimension: None,
        }, Default::default(), &td).create_view(&Default::default());
        let e = |b: u32, r| BindGroupEntry { binding: b, resource: r };
        let bg0 = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.bgl0, entries: &[
            e(0, ub.as_entire_binding()), e(1, BindingResource::TextureView(&self.noise)), e(2, BindingResource::Sampler(&self.lin)),
            e(3, BindingResource::TextureView(&smv)), e(4, BindingResource::Sampler(&self.cmp)), e(7, BindingResource::TextureView(&shapes)) ] });
        let bgt = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.bgl_tone, entries: &[
            e(0, ub.as_entire_binding()), e(1, BindingResource::TextureView(&self.noise)), e(2, BindingResource::Sampler(&self.lin)),
            e(3, BindingResource::TextureView(&smv)), e(4, BindingResource::Sampler(&self.cmp)) ] });
        let bgf = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.bgl_filter, entries: &[
            e(0, ub.as_entire_binding()), e(1, BindingResource::TextureView(&self.noise)), e(2, BindingResource::Sampler(&self.lin)),
            e(8, BindingResource::TextureView(&light)) ] });
        let bgp = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.bgl_post, entries: &[
            e(0, ub.as_entire_binding()), e(1, BindingResource::TextureView(&self.noise)), e(2, BindingResource::Sampler(&self.lin)),
            e(5, BindingResource::TextureView(&flat)), e(6, BindingResource::TextureView(&tt)) ] });
        let mut enc = d.create_command_encoder(&Default::default());
        for i in 0..2 {
            // The shadow pass reads its matrix from `vp` of its own small uniform.
            let mut gs = g;
            gs.vp = g.shadow[i];
            let ubs = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&gs), usage: BufferUsages::UNIFORM });
            let bg = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.shadow.get_bind_group_layout(0), entries: &[BindGroupEntry { binding: 0, resource: ubs.as_entire_binding() }] });
            let lv = sm_t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: i as u32, array_layer_count: Some(1), ..Default::default() });
            let (vb, ib, n) = bufs(cast[i]);
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &lv, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() });
            p.set_pipeline(&self.shadow);
            p.set_bind_group(0, &bg, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..n, 0, 0..1);
        }
        let (vb, ib, n) = bufs(all);
        // Only forms (parts of the two people) go through the light pass.
        let forms: Vec<u32> = all.i.chunks_exact(3).filter(|t| all.v[t[0] as usize].mat >> 8 > 0).flatten().copied().collect();
        let fib = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(if forms.is_empty() { &[0u32, 0, 0] } else { &forms }), usage: BufferUsages::INDEX });
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: None,
                color_attachments: &[Some(RenderPassColorAttachment { view: &light, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &ldp, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: None }), ..Default::default() });
            p.set_pipeline(&self.tone);
            p.set_bind_group(0, &bgt, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(fib.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..forms.len() as u32, 0, 0..1);
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: None,
                color_attachments: &[Some(RenderPassColorAttachment { view: &shapes, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } })], ..Default::default() });
            p.set_pipeline(&self.filter);
            p.set_bind_group(0, &bgf, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: None,
                color_attachments: &[Some(RenderPassColorAttachment { view: &ms, depth_slice: None, resolve_target: Some(&flat), ops: Operations { load: LoadOp::Clear(Color { r: 0.06, g: 0.14, b: 0.16, a: 1.0 }), store: StoreOp::Discard } })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &dp, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: None }), ..Default::default() });
            p.set_pipeline(&self.paint);
            p.set_bind_group(0, &bg0, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..n, 0, 0..1);
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: None,
                color_attachments: &[Some(RenderPassColorAttachment { view: &outv, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })], ..Default::default() });
            p.set_pipeline(&self.post);
            p.set_bind_group(0, &bgp, &[]);
            p.draw(0..3, 0..1);
        }
        let row = (w * 4).div_ceil(256) * 256;
        let rb = d.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        enc.copy_texture_to_buffer(out.as_image_copy(), TexelCopyBufferInfo { buffer: &rb, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.queue.submit([enc.finish()]);
        rb.map_async(MapMode::Read, .., |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        let data = rb.get_mapped_range(..).unwrap();
        let mut img = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h { img.extend_from_slice(&data[(y * row) as usize..][..(w * 4) as usize]); }
        img
    }
}

pub fn save(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    e.write_header().unwrap().write_image_data(&rgb).unwrap();
}
/// Back from a file `save` wrote: width, height, RGBA.
pub fn load(path: &str) -> (u32, u32, Vec<u8>) {
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap())).read_info().unwrap();
    let mut rgb = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut rgb).unwrap();
    (i.width, i.height, rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect())
}
