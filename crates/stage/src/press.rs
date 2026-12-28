//! The printing press. Offscreen for now. Four small passes: lamp shadow map, carve (forward),
//! contour seeds + jump flood, and the print composite.
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use interp_gfx::{Gpu, wgpu};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Vtx {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub rest: [f32; 3],
    pub st: [f32; 2],
    pub a: [f32; 4],
    pub ids: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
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
    pub mats: [MatU; 28],
    pub chars: [CharU; 2],
}

pub const SHADOW: u32 = 2048;
const CH: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SEED: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Uint;
const DEP: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct Press {
    shadow: wgpu::RenderPipeline,
    carve: wgpu::RenderPipeline,
    seed: wgpu::RenderPipeline,
    flood: wgpu::RenderPipeline,
    print: wgpu::RenderPipeline,
    b0: wgpu::BindGroupLayout,
    b1: wgpu::BindGroupLayout,
    b2: wgpu::BindGroupLayout,
    bl: wgpu::BindGroupLayout,
    face_view: wgpu::TextureView,
    cmp: wgpu::Sampler,
    lin: wgpu::Sampler,
}
pub struct Frame<'a> {
    pub g: Globals,
    pub v: &'a [Vtx],
    pub i: &'a [u32],
    pub cast: usize, // first `cast` indices throw shadows
    pub w: u32,
    pub h: u32,
    pub ss: u32,
    pub text: Option<(&'a [u8], u32, u32)>,
}

pub fn light_mats(l: Vec3) -> [[[f32; 4]; 4]; 5] {
    let p = Mat4::perspective_rh(96f32.to_radians(), 1.0, 4.0, 420.0) /* a little over 90 so filter taps never leave the face */;
    let f = |d: Vec3, u: Vec3| (p * Mat4::look_to_rh(l, d, u)).to_cols_array_2d();
    [f(Vec3::X, Vec3::Y), f(-Vec3::X, Vec3::Y), f(-Vec3::Y, Vec3::Z), f(-Vec3::Z, Vec3::Y), f(Vec3::Z, Vec3::Y)]
}

impl Press {
    pub fn new(gpu: &Gpu, face: &[Vec<u8>], face_dim: u32) -> Press {
        let (dev, q) = (&gpu.device, &gpu.queue);
        let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("common.wgsl"), include_str!("carve.wgsl")).into()),
        });
        let pm = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("common.wgsl"), include_str!("print.wgsl")).into()),
        });
        use wgpu::*;
        let vf = ShaderStages::VERTEX_FRAGMENT;
        let ub = |b, dynamic| BindGroupLayoutEntry {
            binding: b,
            visibility: vf,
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
        let d2 = TextureViewDimension::D2;
        let bgl = |e: &[BindGroupLayoutEntry]| {
            dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: e })
        };
        let bl = bgl(&[ub(0, true)]);
        let b0 = bgl(&[
            ub(0, false),
            tx(1, TextureSampleType::Depth, TextureViewDimension::D2Array),
            sp(2, SamplerBindingType::Comparison),
            tx(3, fl, TextureViewDimension::D2Array),
            sp(4, SamplerBindingType::Filtering),
        ]);
        let b1 = bgl(&[ub(0, false), tx(1, fl, d2), tx(2, fl, d2), tx(3, TextureSampleType::Depth, d2)]);
        let b2 = bgl(&[
            ub(0, false),
            tx(1, fl, d2),
            tx(2, fl, d2),
            tx(3, TextureSampleType::Depth, d2),
            tx(4, TextureSampleType::Uint, d2),
            sp(5, SamplerBindingType::Filtering),
            tx(6, fl, d2),
        ]);
        let bf = bgl(&[ub(0, true), tx(4, TextureSampleType::Uint, d2)]);
        let attrs = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Float32x4, 5 => Uint32];
        let vb = VertexBufferLayout { array_stride: 64, step_mode: VertexStepMode::Vertex, attributes: &attrs };
        let ds = |bias: i32| {
            Some(DepthStencilState {
                format: DEP,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Less),
                stencil: Default::default(),
                bias: DepthBiasState { constant: bias, slope_scale: if bias != 0 { 2.0 } else { 0.0 }, clamp: 0.0 },
            })
        };
        let mk = |m: &ShaderModule,
                  layout: &BindGroupLayout,
                  vs: &str,
                  fs: Option<&str>,
                  bufs: &[Option<VertexBufferLayout>],
                  tg: &[TextureFormat],
                  d: Option<DepthStencilState>| {
            let pl = dev.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            let t: Vec<_> = tg
                .iter()
                .map(|f| Some(ColorTargetState { format: *f, blend: None, write_mask: ColorWrites::ALL }))
                .collect();
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pl),
                vertex: VertexState {
                    module: m,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: bufs,
                },
                primitive: PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: d,
                multisample: Default::default(),
                fragment: fs.map(|e| FragmentState {
                    module: m,
                    entry_point: Some(e),
                    compilation_options: Default::default(),
                    targets: &t,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shadow = mk(&sm, &bl, "vs_shadow", None, &[Some(vb.clone())], &[], ds(2));
        let carve = mk(&sm, &b0, "vs", Some("fs"), &[Some(vb.clone())], &[CH, CH], ds(0));
        let seed = mk(&pm, &b1, "vs_full", Some("fs_seed"), &[], &[SEED], None);
        let flood = mk(&pm, &bf, "vs_full", Some("fs_flood"), &[], &[SEED], None);
        let print = mk(&pm, &b2, "vs_full", Some("fs_print"), &[], &[CH], None);
        let layers = face.len() as u32;
        let ft = dev.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d { width: face_dim, height: face_dim, depth_or_array_layers: layers },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: CH,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (l, d) in face.iter().enumerate() {
            q.write_texture(
                TexelCopyTextureInfo {
                    texture: &ft,
                    mip_level: 0,
                    origin: Origin3d { x: 0, y: 0, z: l as u32 },
                    aspect: TextureAspect::All,
                },
                d,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(face_dim * 4), rows_per_image: Some(face_dim) },
                Extent3d { width: face_dim, height: face_dim, depth_or_array_layers: 1 },
            );
        }
        let face_view = ft.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let cmp = dev.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let lin = dev.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Press {
            shadow,
            carve,
            seed,
            flood,
            print,
            b0,
            b1,
            b2: {
                let _ = &b2;
                b2
            },
            bl: {
                let _ = &bf;
                bl
            },
            face_view,
            cmp,
            lin,
        }
    }

    /// Render one frame and return w*h RGBA.
    pub fn render(&self, gpu: &Gpu, f: &Frame) -> (Vec<u8>, f32) {
        use wgpu::*;
        let t0 = std::time::Instant::now();
        let (w, h) = (f.w * f.ss, f.h * f.ss);
        let (dev, q) = (&gpu.device, &gpu.queue);
        let buf = |data: &[u8], u: BufferUsages| {
            let b = dev.create_buffer(&BufferDescriptor {
                label: None,
                size: (data.len() as u64).max(16).next_multiple_of(16),
                usage: u | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            q.write_buffer(&b, 0, data);
            b
        };
        let mut g = f.g;
        g.res = [w as f32, h as f32, f.ss as f32, 0.0];
        let ub = buf(bytemuck::bytes_of(&g), BufferUsages::UNIFORM);
        let vb = buf(bytemuck::cast_slice(f.v), BufferUsages::VERTEX);
        let ib = buf(bytemuck::cast_slice(f.i), BufferUsages::INDEX);
        let mut lm = vec![0u8; 256 * 5];
        for k in 0..5 {
            lm[k * 256..k * 256 + 64].copy_from_slice(bytemuck::bytes_of(&g.lvp[k]));
        }
        let lb = buf(&lm, BufferUsages::UNIFORM);
        let tex = |w, h, l, fm, u| {
            dev.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d { width: w, height: h, depth_or_array_layers: l },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: fm,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | u,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let none = TextureUsages::empty();
        let sh = tex(SHADOW, SHADOW, 5, DEP, none);
        let shv = sh.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let c0 = tex(w, h, 1, CH, none).create_view(&Default::default());
        let c1 = tex(w, h, 1, CH, none).create_view(&Default::default());
        let dv = tex(w, h, 1, DEP, none).create_view(&Default::default());
        let s = [
            tex(w, h, 1, SEED, none).create_view(&Default::default()),
            tex(w, h, 1, SEED, none).create_view(&Default::default()),
        ];
        let out = tex(f.w, f.h, 1, CH, TextureUsages::COPY_SRC);
        let ov = out.create_view(&Default::default());
        let (td, tw, th) = f.text.unwrap_or((&[0; 4], 1, 1));
        let tt = tex(tw, th, 1, if f.text.is_some() { CH } else { CH }, TextureUsages::COPY_DST);
        q.write_texture(
            tt.as_image_copy(),
            td,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(tw * 4), rows_per_image: Some(th) },
            Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
        );
        let ttv = tt.create_view(&Default::default());
        let bg = |l: &BindGroupLayout, e: &[(u32, BindingResource)]| {
            let e: Vec<_> = e.iter().map(|(b, r)| BindGroupEntry { binding: *b, resource: r.clone() }).collect();
            dev.create_bind_group(&BindGroupDescriptor { label: None, layout: l, entries: &e })
        };
        let view = BindingResource::TextureView;
        let lbg = bg(
            &self.bl,
            &[(
                0,
                BindingResource::Buffer(BufferBinding { buffer: &lb, offset: 0, size: std::num::NonZeroU64::new(64) }),
            )],
        );
        let bg0 = bg(
            &self.b0,
            &[
                (0, ub.as_entire_binding()),
                (1, view(&shv)),
                (2, BindingResource::Sampler(&self.cmp)),
                (3, view(&self.face_view)),
                (4, BindingResource::Sampler(&self.lin)),
            ],
        );
        let bg1 = bg(&self.b1, &[(0, ub.as_entire_binding()), (1, view(&c0)), (2, view(&c1)), (3, view(&dv))]);
        let mut fl = vec![0u8; 256 * 4];
        let steps = [8u32 * f.ss / 2, 4 * f.ss / 2, 2 * f.ss / 2, 1];
        for (k, st) in steps.iter().enumerate() {
            fl[k * 256..k * 256 + 4].copy_from_slice(&(*st.max(&1)).to_le_bytes());
        }
        let fb = buf(&fl, BufferUsages::UNIFORM);
        let bfl = self.flood.get_bind_group_layout(0);
        let fbg: Vec<_> = (0..2)
            .map(|k| {
                bg(
                    &bfl,
                    &[
                        (
                            0,
                            BindingResource::Buffer(BufferBinding {
                                buffer: &fb,
                                offset: 0,
                                size: std::num::NonZeroU64::new(16),
                            }),
                        ),
                        (4, view(&s[k])),
                    ],
                )
            })
            .collect();
        let bg2 = bg(
            &self.b2,
            &[
                (0, ub.as_entire_binding()),
                (1, view(&c0)),
                (2, view(&c1)),
                (3, view(&dv)),
                (4, view(&s[0])),
                (5, BindingResource::Sampler(&self.lin)),
                (6, view(&ttv)),
            ],
        );
        let mut e = dev.create_command_encoder(&Default::default());
        let clear = |v: Color| Operations { load: LoadOp::Clear(v), store: StoreOp::Store };
        for k in 0..5u32 {
            let lv = sh.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: k,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let mut p = e.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &lv,
                    depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            p.set_pipeline(&self.shadow);
            p.set_bind_group(0, &lbg, &[k * 256]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..f.cast as u32, 0, 0..1);
        }
        {
            let ca = |v| {
                Some(RenderPassColorAttachment {
                    view: v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: clear(Color::TRANSPARENT),
                })
            };
            let mut p = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[ca(&c0), ca(&c1)],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &dv,
                    depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            p.set_pipeline(&self.carve);
            p.set_bind_group(0, &bg0, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..f.i.len() as u32, 0, 0..1);
        }
        let mut full = |pipe: &RenderPipeline, b: &BindGroup, off: &[u32], tgt: &TextureView| {
            let mut p = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: tgt,
                    depth_slice: None,
                    resolve_target: None,
                    ops: clear(Color::BLACK),
                })],
                ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, b, off);
            p.draw(0..3, 0..1);
        };
        full(&self.seed, &bg1, &[], &s[0]);
        for k in 0..4 {
            full(&self.flood, &fbg[k & 1], &[k as u32 * 256], &s[1 - (k & 1)]);
        }
        full(&self.print, &bg2, &[], &ov);
        let bpr = (f.w * 4).next_multiple_of(256);
        let rb = dev.create_buffer(&BufferDescriptor {
            label: None,
            size: (bpr * f.h) as u64,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        e.copy_texture_to_buffer(
            out.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &rb,
                layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(f.h) },
            },
            Extent3d { width: f.w, height: f.h, depth_or_array_layers: 1 },
        );
        q.submit([e.finish()]);
        rb.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        dev.poll(PollType::wait_indefinitely()).unwrap();
        let m = rb.slice(..).get_mapped_range();
        #[allow(clippy::needless_borrow)]
        let m = m.unwrap();
        let mut o = Vec::with_capacity((f.w * f.h * 4) as usize);
        for y in 0..f.h {
            let s = (y * bpr) as usize;
            o.extend_from_slice(&m[s..s + (f.w * 4) as usize]);
        }
        (o, t0.elapsed().as_secs_f32() * 1000.0)
    }
}
