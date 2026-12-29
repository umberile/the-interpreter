//! How long the graphics card takes over each pass of a print, by its own clock. Nobody waits for the answer: it
//! comes a few frames later.
use crate::press::Pass;
use interp_gfx::{Gpu, wgpu};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use wgpu::*;

/// Passes that can be timed in one go, and how many goes can be under way.
const PASSES: u32 = 16;
const GOES: u32 = 6;

const FREE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;

struct Go {
    buffer: Buffer,
    state: Arc<AtomicU8>,
    /// Which passes they were, and how much of each.
    passes: Vec<(Pass, f32)>,
}
pub struct Clock {
    set: QuerySet,
    sums: Buffer,
    goes: Vec<Go>,
    /// The one being written.
    now: Option<usize>,
    /// Milliseconds from one tick to the next.
    tick: f64,
}

impl Clock {
    /// Nothing if the card has no such clock.
    pub fn new(gpu: &Gpu) -> Option<Clock> {
        if !gpu.device.features().contains(Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage, size| {
            gpu.device.create_buffer(&BufferDescriptor { label: Some("times"), size, usage, mapped_at_creation: false })
        };
        let bytes = PASSES as u64 * 16;
        Some(Clock {
            set: gpu.device.create_query_set(&QuerySetDescriptor {
                label: Some("times"),
                ty: QueryType::Timestamp,
                count: PASSES * 2 * GOES,
            }),
            sums: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC, bytes * GOES as u64),
            goes: (0..GOES)
                .map(|_| Go {
                    buffer: buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST, bytes),
                    state: Arc::new(AtomicU8::new(FREE)),
                    passes: vec![],
                })
                .collect(),
            now: None,
            tick: gpu.queue.get_timestamp_period() as f64 / 1e6,
        })
    }
    /// Some passes are about to be written down. If all goes are under way still, these are not timed.
    pub fn begin(&mut self) {
        self.now = self.goes.iter().position(|g| g.state.load(Ordering::Acquire) == FREE);
        if let Some(k) = self.now {
            self.goes[k].passes.clear();
        }
    }
    /// For the next pass, which draws this much of the picture.
    pub fn stamp(&mut self, pass: Pass, share: f32) -> Option<RenderPassTimestampWrites<'_>> {
        let k = self.now?;
        let n = self.goes[k].passes.len() as u32;
        if n == PASSES {
            return None;
        }
        self.goes[k].passes.push((pass, share));
        let at = (k as u32 * PASSES + n) * 2;
        Some(RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(at),
            end_of_pass_write_index: Some(at + 1),
        })
    }
    /// After the last of them, before they are sent off.
    pub fn end(&mut self, e: &mut CommandEncoder) {
        let Some(k) = self.now else { return };
        let (from, n) = (k as u32 * PASSES * 2, self.goes[k].passes.len() as u32 * 2);
        if n == 0 {
            self.now = None;
            return;
        }
        let at = from as u64 * 8;
        e.resolve_query_set(&self.set, from..from + n, &self.sums, at);
        e.copy_buffer_to_buffer(&self.sums, at, &self.goes[k].buffer, 0, n as u64 * 8);
    }
    /// They are on their way.
    pub fn sent(&mut self) {
        let Some(k) = self.now.take() else { return };
        let g = &self.goes[k];
        g.state.store(WAITING, Ordering::Release);
        let state = g.state.clone();
        g.buffer.slice(..).map_async(MapMode::Read, move |r| {
            state.store(if r.is_ok() { READY } else { FREE }, Ordering::Release);
        });
    }
    /// What is under way was for plates that are gone.
    pub fn forget(&mut self) {
        self.goes.iter_mut().for_each(|g| g.passes.clear());
    }
    /// What has come back since: the pass, how much of it, and milliseconds.
    pub fn read(&mut self, mut each: impl FnMut(Pass, f32, f32)) {
        for g in &mut self.goes {
            if g.state.load(Ordering::Acquire) != READY {
                continue;
            }
            if let Ok(d) = g.buffer.slice(..).get_mapped_range() {
                let at = |i: usize| u64::from_le_bytes(d[i * 8..i * 8 + 8].try_into().unwrap());
                for (i, (pass, share)) in g.passes.iter().enumerate() {
                    let ms = at(i * 2 + 1).wrapping_sub(at(i * 2)) as f64 * self.tick;
                    // Some clocks jump when the card changes its pace.
                    if ms > 0.0 && ms < 5000.0 {
                        each(*pass, *share, ms as f32);
                    }
                }
            }
            g.buffer.unmap();
            g.state.store(FREE, Ordering::Release);
        }
    }
}
