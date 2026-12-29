//! The helper that bends the people while the window goes on drawing. It always works on the newest view it was
//! given, one print ahead, and sends back only what is different from the last one.
use crate::body::*;
use crate::chr::*;
use crate::geo::*;
use crate::hand;
use crate::hold::{self, Hold};
use crate::keep;
use crate::room::{self, Room, Sculpts};
use crate::{LAMP, View};
use glam::Vec3;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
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
    /// The only places in the room that look different from the last print, if they are few.
    pub places: Option<Vec<(Vec3, Vec3)>>,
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
    /// What moved by itself in the last print.
    moving: [Geo; room::MOVING],
    spare: Vec<Vec<Live>>,
}
/// How a hand closed on what it holds, and for which wish: searching for it is slow and seldom needed.
#[derive(Default, Clone, Copy)]
struct Closed(Option<(hand::HandPose, Hold, hand::HandPose)>);

impl Poser {
    /// Close hands on what they hold, and turn them the way it is held.
    pub fn grip(&mut self, m: &Model, view: &View) -> [Pose; 2] {
        let mut out = view.people;
        for w in 0..2 {
            for s in 0..2 {
                let (h, spec, arm) = (view.holds[w][s], &m.cast[w].spec, &mut out[w].arm[s]);
                if h == Hold::Nothing {
                    continue;
                }
                let turned = h.turn([1.0, -1.0][w], near(w, s), spec.root.transform_vector3(arm.fingers));
                if let Some((f, b)) = turned {
                    let to = spec.root.inverse();
                    (arm.fingers, arm.back) = (to.transform_vector3(f), to.transform_vector3(b));
                }
                let c = &mut self.closed[w][s];
                let closed = c.0.filter(|(a, b, _)| *a == arm.pose && *b == h).map(|c| c.2);
                let p = closed.unwrap_or_else(|| h.fingers(&spec.hand, &arm.pose));
                *c = Closed(Some((arm.pose, h, p)));
                arm.pose = p;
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
        let mut calm = true;
        if self.held != Some((people, view.holds)) {
            calm = false;
            self.held = Some((people, view.holds));
            let mut g = Geo::default();
            for w in 0..2 {
                for s in 0..2 {
                    if view.holds[w][s] != Hold::Nothing {
                        let tip = m.cast[w].pencil_line(&people[w], s);
                        let hm = m.cast[w].hand_mat(&people[w], s);
                        let (spec, pose) = (&m.cast[w].spec.hand, &people[w].arm[s].pose);
                        hold::held(&mut g, view.holds[w][s], &hm, spec, pose, tip, near(w, s), &m.sculpts);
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
        let light = |r: &Room| (r.lamp, r.chin);
        calm &= self.room.as_ref().map(light) == Some(light(r));
        if self.room.as_ref().map(lying) != Some(lying(r)) {
            calm = false;
            made.things = Some(room::things(r, &m.sculpts));
        }
        if self.room.as_ref() != Some(r) {
            let new = room::moving(r, crate::BULB);
            let other: Vec<_> = new.iter().zip(&self.moving).filter(|(a, b)| !a.same(b)).collect();
            if calm {
                made.places = Some(other.iter().flat_map(|(a, b)| [a.bounds(), b.bounds()]).flatten().collect());
            }
            if !other.is_empty() {
                let mut k = Mesh::default();
                new.iter().for_each(|g| k.take(g, false));
                made.moving = Some(k);
            }
            self.moving = new;
        } else if calm {
            made.places = Some(vec![]);
        }
        self.room = Some(r.clone());
        made.view = Some(view);
        made.ms = t0.elapsed().as_secs_f32() * 1000.0;
        made
    }
}
/// Is this hand the one on the player's side? They sit across from each other, so it is another one for each.
fn near(who: usize, side: usize) -> bool {
    (who == 0) == (side == 1)
}
/// Threads to use: one is left for the window.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 6)
}

type Make = Box<dyn FnMut(Box<View>, Made) -> Made + Send>;
/// What came back from the helper.
pub enum Got {
    /// Nothing yet.
    Nothing,
    Made(Made),
    /// It could not bend this view, and why. It is ready for the next.
    Failed(String),
    /// Its thread is gone, and with it the view. From now on the work is done by whoever asks.
    Gone(String),
}
type Answer = Result<Made, String>;
pub struct Helper {
    /// None when the thread is gone.
    to: Option<Sender<(Box<View>, Made)>>,
    from: Receiver<Answer>,
    /// A view is being worked on.
    pub busy: bool,
    spare: Made,
    /// Another one like it, for the time when the thread is gone.
    make: Box<dyn Fn() -> Make + Send>,
    here: Option<Make>,
    ready: Option<Answer>,
}
/// Bend a view. If that goes wrong nothing of it may be used, and the next one starts from nothing.
fn attempt(make: &mut Make, fresh: &dyn Fn() -> Make, view: Box<View>, old: Made) -> Answer {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make(view, old))).map_err(|e| {
        *make = fresh();
        reason(&*e)
    })
}
/// What a thread said when it stopped.
pub(crate) fn reason(e: &(dyn std::any::Any + Send)) -> String {
    let text = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string()));
    text.unwrap_or("for an unknown reason".into())
}
impl Helper {
    pub fn new(m: Arc<Model>) -> Helper {
        Helper::with(move || {
            let (m, mut poser) = (m.clone(), Poser::default());
            Box::new(move |view, old| poser.make(&m, view, old))
        })
    }
    fn with(make: impl Fn() -> Make + Send + Clone + 'static) -> Helper {
        let (to, orders) = channel::<(Box<View>, Made)>();
        let (back, from) = channel();
        let fresh = make.clone();
        let thread = std::thread::Builder::new().name("press helper".into()).spawn(move || {
            let mut bend = fresh();
            while let Ok((view, old)) = orders.recv() {
                if back.send(attempt(&mut bend, &fresh, view, old)).is_err() {
                    break;
                }
            }
        });
        Helper {
            to: thread.is_ok().then_some(to), // without a thread it goes slower, but it goes
            from,
            busy: false,
            spare: Made::default(),
            make: Box::new(make),
            here: None,
            ready: None,
        }
    }
    pub fn ask(&mut self, view: Box<View>) {
        self.busy = true;
        let mut order = (view, std::mem::take(&mut self.spare));
        if let Some(to) = &self.to {
            match to.send(order) {
                Ok(()) => return,
                Err(back) => order = back.0,
            }
            self.to = None;
        }
        let bend = self.here.get_or_insert_with(|| (self.make)());
        self.ready = Some(attempt(bend, &self.make, order.0, order.1));
    }
    /// What the helper has ready. `wait` until it has something.
    pub fn take(&mut self, wait: bool) -> Got {
        if !self.busy {
            return Got::Nothing;
        }
        let got = match self.ready.take() {
            Some(m) => Ok(m),
            None if wait => self.from.recv().map_err(|_| TryRecvError::Disconnected),
            None => self.from.try_recv(),
        };
        self.busy = matches!(got, Err(TryRecvError::Empty));
        match got {
            Ok(Ok(m)) => Got::Made(m),
            Ok(Err(why)) => Got::Failed(why),
            Err(TryRecvError::Empty) => Got::Nothing,
            Err(TryRecvError::Disconnected) => {
                self.to = None;
                Got::Gone("the press helper is gone".into())
            }
        }
    }
    /// Give the emptied boxes back.
    pub fn reuse(&mut self, m: Made) {
        self.spare = m;
    }
}
/// How far the setting up has come: what is done of all there is to do, by how long it usually takes. A unit is about
/// a fifth of a millisecond.
#[derive(Default)]
pub struct Meter {
    done: AtomicU32,
    all: AtomicU32,
}
impl Meter {
    /// Both people; the steps in `Asset::build` add up to this.
    pub const PEOPLE: u32 = 10_000;
    /// Reading them from the disk.
    const READING: u32 = 400;

    /// There is so much more to do.
    pub fn expect(&self, n: u32) {
        self.all.fetch_add(n, Ordering::Relaxed);
    }
    pub fn add(&self, n: u32) {
        self.done.fetch_add(n, Ordering::Relaxed);
    }
    /// 0 to 1.
    pub fn get(&self) -> f32 {
        let (done, all) = (self.done.load(Ordering::Relaxed), self.all.load(Ordering::Relaxed));
        (done as f32 / all.max(1) as f32).min(1.0)
    }
}

impl Model {
    pub fn sculpt(meter: &Meter) -> Model {
        Model::spaced(crate::chr::SPACING, meter)
    }
    /// The ones in this file, if it is all right.
    fn kept(file: &Path) -> Option<Model> {
        let cast = keep::read(&std::fs::read(file).ok()?)?;
        // Whatever is wrong with it nevertheless must not cost anybody the picture.
        let whole = move || Model {
            bodies: [Body::new(&cast[0]), Body::new(&cast[1])],
            cast: cast.into(),
            sculpts: Sculpts::new(),
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(whole)).ok()
    }
    /// Coarse people in a fraction of the time, for tests that do not look at faces.
    pub fn rough() -> Model {
        Model::spaced(2.6, &Meter::default())
    }
    fn spaced(spacing: f32, meter: &Meter) -> Model {
        let one = |s| {
            let a = Asset::build_telling(s, spacing, meter);
            let b = Body::new(&a);
            meter.add(50);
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
/// The people being sculpted on threads of their own. `Stage::start` does this and the rest of the setting up.
pub struct Sculpting {
    meter: Arc<Meter>,
    job: Result<std::thread::JoinHandle<Model>, Arc<Model>>,
}
impl Sculpting {
    pub fn start() -> Sculpting {
        Sculpting::kept_in(None)
    }
    /// Take them out of this file, if they are in it. Otherwise sculpt them and put them there for the next time.
    pub fn kept_in(file: Option<PathBuf>) -> Sculpting {
        // Somebody who stretches the mesh wants to see that.
        let file = file.filter(|_| std::env::var_os("LINO_MESH").is_none());
        let there = file.as_deref().is_some_and(keep::there);
        let meter = Arc::new(Meter::default());
        meter.expect(if there { Meter::READING } else { Meter::PEOPLE });
        let m = meter.clone();
        let job = std::thread::Builder::new()
            .name("sculptor".into())
            .spawn(move || {
                if let Some(kept) = file.as_deref().filter(|_| there).and_then(Model::kept) {
                    m.add(Meter::READING);
                    return kept;
                }
                if there {
                    m.expect(Meter::PEOPLE);
                }
                let made = Model::sculpt(&m);
                if let Some(file) = file {
                    let all = keep::write(&made.cast);
                    // If it cannot be stored they are sculpted again the next time, and that is all.
                    let store = move || keep::store(&file, &all).ok();
                    std::thread::Builder::new().name("keeper".into()).spawn(store).ok();
                }
                made
            })
            .expect("could not start a thread");
        Sculpting { meter, job: Ok(job) }
    }
    /// They are there already.
    pub fn done(people: Arc<Model>) -> Sculpting {
        Sculpting { meter: Default::default(), job: Err(people) }
    }
    pub(crate) fn meter(&self) -> Arc<Meter> {
        self.meter.clone()
    }
    /// 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.ready() { 1.0 } else { self.meter.get().min(0.99) }
    }
    pub fn ready(&self) -> bool {
        self.job.as_ref().map_or(true, |j| j.is_finished())
    }
    /// The finished people; waits if they are not finished.
    pub fn finish(self) -> Arc<Model> {
        match self.job {
            Err(people) => people,
            Ok(job) => match job.join() {
                Ok(m) => Arc::new(m),
                Err(e) => panic!("the sculptor stopped: {}", reason(&*e)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> Box<View> {
        let people = [crate::cast::prisoner_hero(), crate::cast::inspector_hero()];
        Box::new(View { people, holds: [[Hold::Nothing; 2]; 2], room: Room::default() })
    }
    fn wait(h: &mut Helper) -> Got {
        h.take(true)
    }

    /// Whoever comes back finds them where they were left, and a spoilt file costs nothing but time.
    #[test]
    fn people_are_sculpted_once() {
        let file = std::env::temp_dir().join(format!("interp-people-{}", std::process::id())).join("people.bin");
        keep::store(&file, &keep::write(&Model::rough().cast)).unwrap();
        let s = Sculpting::kept_in(Some(file.clone()));
        assert_eq!(s.meter.all.load(Ordering::Relaxed), Meter::READING);
        let meter = s.meter();
        s.finish();
        assert_eq!(meter.get(), 1.0);
        assert!(Model::kept(&file).is_some());
        let mut all = std::fs::read(&file).unwrap();
        let k = all.len() / 2;
        all[k] ^= 1;
        std::fs::write(&file, all).unwrap();
        assert!(keep::there(&file) && Model::kept(&file).is_none());
        std::fs::remove_dir_all(file.parent().unwrap()).ok();
    }

    #[test]
    fn the_bar_ends_where_the_work_does() {
        let meter = Meter::default();
        meter.expect(Meter::PEOPLE);
        Model::spaced(2.6, &meter);
        assert_eq!(meter.done.load(Ordering::Relaxed), Meter::PEOPLE);
    }

    #[test]
    fn a_view_that_cannot_be_bent_is_skipped() {
        let mut h = Helper::with(|| {
            Box::new(|v: Box<View>, _| {
                assert!(v.room.minutes > 0.0, "no such time");
                Made { view: Some(v), ..Default::default() }
            })
        });
        let mut bad = view();
        bad.room.minutes = -1.0;
        h.ask(bad);
        assert!(matches!(wait(&mut h), Got::Failed(why) if why.contains("no such time")));
        assert!(!h.busy);
        h.ask(view());
        assert!(matches!(wait(&mut h), Got::Made(_)), "and the next one is not");
    }

    #[test]
    fn without_its_thread_the_work_is_done_here() {
        let mut h = Helper::with(|| Box::new(|v: Box<View>, _| Made { view: Some(v), ..Default::default() }));
        // as if the thread had died with a view in its hands
        (h.to, h.from) = (None, channel().1);
        h.busy = true;
        assert!(matches!(h.take(false), Got::Gone(_)));
        assert!(!h.busy);
        h.ask(view());
        assert!(matches!(h.take(false), Got::Made(_)));
        assert!(matches!(h.take(true), Got::Nothing));
    }
}
