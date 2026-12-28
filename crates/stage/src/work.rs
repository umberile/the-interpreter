//! The helper that bends the people while the window goes on drawing. It always works on the newest view it was
//! given, one print ahead, and sends back only what is different from the last one.
use crate::body::*;
use crate::chr::*;
use crate::geo::*;
use crate::hand;
use crate::room::{self, Hold, Room, Sculpts};
use crate::sdf::*;
use crate::{LAMP, View};
use glam::Mat4;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

/// Both people and the sculpted things, ready to be bent.
pub struct Model {
    pub cast: Arc<[Asset; 2]>,
    pub bodies: [Body; 2],
    pub sculpts: Sculpts,
}

/// Everything the press needs to go from the last print to the next.
#[derive(Default)]
pub struct Made {
    pub view: Option<Box<View>>,
    /// Person, first point, the points of one group.
    pub bent: Vec<(usize, usize, Vec<Live>)>,
    pub parts: [Vec<Part>; 2],
    pub held: Option<Mesh>,
    pub things: Option<Mesh>,
    pub moving: Option<Mesh>,
    pub drawn: [Drawn; 2],
    /// Milliseconds it took.
    pub ms: f32,
}

/// Remembers the last view, so that only what changed is worked out again.
#[derive(Default)]
pub struct Poser {
    keys: [[Vec<u32>; GROUPS]; 2],
    parts: [Vec<Part>; 2],
    closed: [[Closed; 2]; 2],
    held: Option<([Pose; 2], [[Hold; 2]; 2])>,
    room: Option<Room>,
    spare: Vec<Vec<Live>>,
}
/// How a hand closed on what it holds, and for which wish: searching for it is slow and seldom needed.
#[derive(Default, Clone, Copy)]
struct Closed(Option<(hand::HandPose, Hold, hand::HandPose)>);

impl Poser {
    /// Close hands on what they hold.
    pub fn grip(&mut self, m: &Model, view: &View) -> [Pose; 2] {
        let mut out = view.people;
        for w in 0..2 {
            for s in 0..2 {
                let (h, want) = (view.holds[w][s], out[w].arm[s].pose);
                let c = &mut self.closed[w][s];
                if let Some((a, b, p)) = c.0
                    && a == want
                    && b == h
                {
                    out[w].arm[s].pose = p;
                    continue;
                }
                let spec = &m.cast[w].spec.hand;
                let p = match h {
                    Hold::Pencil | Hold::Spoon => hand::pinch(spec, &want, 0.75),
                    Hold::Cup | Hold::ChippedCup => {
                        let (q, r) = room::CUP;
                        let to = q.inverse();
                        hand::close_on(spec, &hand::AROUND, 0.0, &Mat4::IDENTITY, &|p| {
                            let p = to.transform_point3(p);
                            (v(p.x, 0., p.z).length() - r).max(p.y - 7.6).max(-p.y)
                        })
                    }
                    _ => want,
                };
                c.0 = Some((want, h, p));
                out[w].arm[s].pose = p;
            }
        }
        out
    }

    pub fn make(&mut self, m: &Model, view: Box<View>, mut old: Made) -> Made {
        let t0 = Instant::now();
        self.spare.extend(old.bent.drain(..).map(|b| b.2));
        let people = self.grip(m, &view);
        // --- which groups moved
        let mut jobs = vec![];
        for w in 0..2 {
            let keys = m.bodies[w].keys(&people[w]);
            if self.parts[w].is_empty() {
                self.parts[w] = m.bodies[w].mesh.parts.clone();
            }
            for (g, k) in keys.into_iter().enumerate() {
                if k != self.keys[w][g] {
                    self.keys[w][g] = k;
                    let n = m.bodies[w].groups[g].len();
                    let mut buf = self.spare.pop().unwrap_or_default();
                    buf.resize(n, Live::default());
                    jobs.push((w, g, buf));
                }
            }
        }
        // the big ones first, shared between a few hands
        jobs.sort_by_key(|j| std::cmp::Reverse(j.2.len()));
        let done = std::sync::Mutex::new(vec![]);
        let list = std::sync::Mutex::new(jobs.into_iter());
        let work = || {
            loop {
                let Some((w, g, mut buf)) = list.lock().unwrap().next() else { break };
                m.bodies[w].pose(&m.cast[w], &people[w], LAMP, g, &mut buf);
                let mut balls = vec![];
                m.bodies[w].balls(g, &buf, &mut balls);
                done.lock().unwrap().push((w, g, buf, balls));
            }
        };
        let n = list.lock().unwrap().len();
        if n > 0 {
            std::thread::scope(|s| {
                for _ in 1..threads().min(3).min(n) {
                    s.spawn(work);
                }
                work();
            });
        }
        let mut made = Made::default();
        for (w, g, buf, balls) in done.into_inner().unwrap() {
            for (k, at, r) in balls {
                (self.parts[w][k].at, self.parts[w][k].r) = (at, r);
            }
            made.bent.push((w, m.bodies[w].groups[g].start, buf));
        }
        made.parts = self.parts.clone();
        if view.room.has(room::Thing::Glasses)
            && let Some(k) = m.bodies[1].glasses
        {
            (made.parts[1][k].i, made.parts[1][k].s) = (0..0, 0..0); // she has taken them off
        }
        made.drawn = [0, 1].map(|w| m.bodies[w].drawn(&m.cast[w], &people[w], LAMP));
        made.drawn[1].ch.style[1] = view.room.chin as u32 as f32;
        // --- what the hands hold
        if self.held != Some((people, view.holds)) {
            self.held = Some((people, view.holds));
            let mut g = Geo::default();
            for w in 0..2 {
                for s in 0..2 {
                    if view.holds[w][s] != Hold::Nothing {
                        let tip = m.cast[w].pencil_line(&people[w], s);
                        let hm = m.cast[w].hand_mat(&people[w], s);
                        room::held(&mut g, view.holds[w][s], &hm, tip, &m.sculpts);
                    }
                }
            }
            let mut k = Mesh::default();
            k.take(&g, true);
            made.held = Some(k);
        }
        // --- the room: what stands, and what moves by itself
        let r = &view.room;
        let lying = |r: &Room| (r.lines, r.things);
        if self.room.as_ref().map(lying) != Some(lying(r)) {
            made.things = Some(room::things(r, &m.sculpts));
        }
        if self.room.as_ref() != Some(r) {
            let mut g = Geo::default();
            room::moving(&mut g, r, crate::BULB);
            let mut k = Mesh::default();
            k.take(&g, false);
            made.moving = Some(k);
        }
        self.room = Some(r.clone());
        made.view = Some(view);
        made.ms = t0.elapsed().as_secs_f32() * 1000.0;
        made
    }
}
/// Threads to use: one is left for the window.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 6)
}

enum Order {
    Print(Box<View>, Made),
}
pub struct Helper {
    to: Sender<Order>,
    from: Receiver<Made>,
    /// A view is being worked on.
    pub busy: bool,
    spare: Made,
}
impl Helper {
    pub fn new(m: Arc<Model>) -> Helper {
        let (to, orders) = channel::<Order>();
        let (back, from) = channel();
        std::thread::Builder::new()
            .name("press helper".into())
            .spawn(move || {
                let mut poser = Poser::default();
                while let Ok(Order::Print(view, old)) = orders.recv() {
                    if back.send(poser.make(&m, view, old)).is_err() {
                        break;
                    }
                }
            })
            .expect("could not start a thread");
        Helper { to, from, busy: false, spare: Made::default() }
    }
    pub fn ask(&mut self, view: Box<View>) {
        self.to.send(Order::Print(view, std::mem::take(&mut self.spare))).expect("the press helper is gone");
        self.busy = true;
    }
    /// What the helper has ready. `wait` until it has something.
    pub fn take(&mut self, wait: bool) -> Option<Made> {
        if !self.busy {
            return None;
        }
        let got = if wait { self.from.recv().ok() } else { self.from.try_recv().ok() };
        self.busy = got.is_none();
        got
    }
    /// Give the emptied boxes back.
    pub fn reuse(&mut self, m: Made) {
        self.spare = m;
    }
}
/// How far the sculpting has come.
#[derive(Default)]
pub struct Meter {
    done: std::sync::atomic::AtomicU32,
}
impl Meter {
    pub fn add(&self, n: u32) {
        self.done.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn get(&self) -> f32 {
        (self.done.load(std::sync::atomic::Ordering::Relaxed) as f32 / Self::ALL as f32).min(1.0)
    }
    /// Thousandths of the whole; the steps in `Asset::build` add up to this.
    pub const ALL: u32 = 1000;
}

impl Model {
    pub fn sculpt(meter: &Meter) -> Model {
        Model::spaced(crate::chr::SPACING, meter)
    }
    /// Coarse people in a fraction of the time, for tests that do not look at faces.
    pub fn rough() -> Model {
        Model::spaced(2.6, &Meter::default())
    }
    fn spaced(spacing: f32, meter: &Meter) -> Model {
        let one = |s| {
            let a = Asset::build_telling(s, spacing, meter);
            let b = Body::new(&a);
            meter.add(30);
            (a, b)
        };
        let ((a, x), (b, y), sculpts) = std::thread::scope(|s| {
            let a = s.spawn(|| one(crate::cast::prisoner()));
            let b = s.spawn(|| one(crate::cast::inspector()));
            let c = s.spawn(Sculpts::new);
            (a.join().unwrap(), b.join().unwrap(), c.join().unwrap())
        });
        Model { cast: Arc::new([a, b]), bodies: [x, y], sculpts }
    }
}
/// The people being sculpted on threads of their own while the game shows its title.
pub struct Sculpting {
    meter: Arc<Meter>,
    job: std::thread::JoinHandle<Model>,
}
impl Sculpting {
    pub fn start() -> Sculpting {
        let meter = Arc::new(Meter::default());
        let m = meter.clone();
        let job = std::thread::Builder::new()
            .name("sculptor".into())
            .spawn(move || Model::sculpt(&m))
            .expect("could not start a thread");
        Sculpting { meter, job }
    }
    /// 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.ready() { 1.0 } else { self.meter.get().min(0.99) }
    }
    pub fn ready(&self) -> bool {
        self.job.is_finished()
    }
    /// The finished people; waits if they are not finished.
    pub fn finish(self) -> Arc<Model> {
        Arc::new(self.job.join().expect("the sculptor stopped"))
    }
}
