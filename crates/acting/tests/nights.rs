//! What an eye would call wrong, checked in numbers over nights that nobody watches: everybody does everything
//! there is to do, in any order, and the player clicks ahead as often as they like.

use interp_acting::actor::{Actor, Rank, STEP, Wish};
use interp_acting::gestures::{Scene, gesture};
use interp_acting::laid::Push;
use interp_acting::look::{Look, Mood, mood};
use interp_acting::measure::measure;
use interp_acting::rehearse::{Rehearsal, everything};
use interp_acting::score::{At, Gaze};
use interp_acting::{Acting, Now, night::INK_GONE};
use interp_sim::players::PLAYERS;
use interp_sim::*;
use interp_stage::chr::Pose;
use std::sync::Arc;

const PRACTICE: &str = include_str!("../../sim/tests/fixtures/practice.txt");

fn script(text: &str) -> Arc<Script> {
    let (s, problems) = parse(&[("practice.txt", text)]);
    assert!(problems.is_empty(), "{}", problems.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"));
    Arc::new(s)
}
/// Every print of a night by itself.
fn film(text: &str, seed: u64, hurry: f32) -> Vec<(i64, [Pose; 2])> {
    let mut r = Rehearsal::new(script(text), PLAYERS[seed as usize % 5], seed, hurry, false);
    let mut v: Vec<(i64, [Pose; 2])> = vec![];
    while let Some(f) = r.next() {
        if v.last().is_none_or(|l| l.0 != f.print) {
            v.push((f.print, f.pose));
        }
    }
    v
}

#[test]
fn everybody_knows_every_word() {
    for who in [Who::Prisoner, Who::Inspector] {
        for pencil in [false, true] {
            let s = Scene {
                who,
                pencil: pencil && who == Who::Inspector,
                lines: 2.4,
                push: Push::default(),
                number: None,
                take: 5,
            };
            for w in GESTURES {
                let g = gesture(w, &s).unwrap_or_else(|| panic!("{w}"));
                assert!(g.len > 0.4 && g.len < 9.0, "{w} takes {}", g.len);
                assert!(!g.body.is_empty() || !g.eyes.is_empty(), "{w} does nothing");
                // And everything is over when it is over.
                let l = g.body_at(g.len + 0.5);
                l.each(|n, x| assert!(x.abs() < 0.01, "{w} leaves {n} at {x}"));
                for h in &g.hands {
                    assert!(h.last().is_none_or(|c| c.to.is_none()), "{w} does not bring a hand home");
                }
            }
            assert!(gesture("somersault", &s).is_none());
        }
    }
}

#[test]
fn the_handbook_lists_the_same_words() {
    let doc = include_str!("../../../docs/CONTENT.md");
    let part = doc.split("## Behaviour").nth(1).unwrap().split("\n## ").next().unwrap();
    let rows = part.lines().filter(|l| l.starts_with("| ") && l.contains('`'));
    let mut words: Vec<&str> = rows.flat_map(|l| l.split('`').skip(1).step_by(2)).collect();
    let mut known = GESTURES.to_vec();
    (words.sort(), known.sort());
    assert_eq!(words, known);
}

/// The worst that may happen, in centimetres and degrees, and how often in a thousand prints more than half of
/// it may. Where these are not nothing, it is a sleeve in a coat or a print in the middle of something fast.
#[test]
fn hands_go_through_nothing_and_nothing_jumps() {
    let run = |seeds: std::ops::Range<u64>| {
        let (mut prints, mut table, mut body, mut wrong) = (0u32, 0u32, 0u32, vec![]);
        for seed in seeds {
            let hurry = [0.0, 0.4, 1.5, 4.0][seed as usize % 4];
            let mut r =
                Rehearsal::new(script(&everything(PRACTICE, seed)), PLAYERS[seed as usize % 5], seed, hurry, false);
            let mut before: Option<(i64, [Pose; 2])> = None;
            while let Some(f) = r.next() {
                if before.as_ref().is_some_and(|b| b.0 == f.print) {
                    continue;
                }
                let (print, pose) = (f.print, f.pose);
                prints += 1;
                for (k, a) in r.acting.actors().unwrap().into_iter().enumerate() {
                    // Only what came right before can be compared.
                    let was = before.as_ref().filter(|b| b.0 == print - 1).map(|b| &b.1[k]);
                    let m = measure(a, was);
                    let mut no = |what: &str, x: f32, most: f32| {
                        if x > most {
                            wrong.push(format!(
                                "{what} {x:.1}: night {seed}, print {print}, {:?}, {:?}",
                                a.p.who,
                                a.playing()
                            ));
                        }
                    };
                    no("hand in hand", m.hands, 2.7);
                    no("head", m.head, 28.0);
                    for s in 0..2 {
                        no("in the table", m.table[s], 3.8);
                        no("in the body", m.body[s], 3.3);
                        no("wrist", m.wrist[s], 12.6);
                        no("fingertip", m.tip[s], 22.0);
                        no("elbow", m.elbow[s], 20.0);
                        no("too short", m.short[s], 0.6);
                        table += (m.table[s] > 1.0) as u32;
                        body += (m.body[s] > 1.5) as u32;
                    }
                }
                before = Some((print, pose));
            }
        }
        (prints, table, body, wrong)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..3).map(|t| s.spawn(move || run(t * 5..t * 5 + 5))).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let wrong: Vec<_> = all.iter().flat_map(|a| a.3.clone()).collect();
    assert!(wrong.is_empty(), "{} things\n{}", wrong.len(), wrong.join("\n"));
    let sum = all.iter().fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    assert!(sum.0 > 6000, "only {} prints", sum.0);
    assert!(sum.1 * 1000 < sum.0 * 5, "{} of {} prints have a hand in the table", sum.1, sum.0);
    assert!(sum.2 * 1000 < sum.0 * 3, "{} of {} prints have a hand in the body", sum.2, sum.0);
}

/// A word by itself, from every way of sitting. What the nights above may do for a print in a thousand when one thing
/// is cut short by another, nobody may do here.
#[test]
fn every_word_alone_is_clean_from_every_seat() {
    let mut wrong = vec![];
    for who in [Who::Prisoner, Who::Inspector] {
        let exact = interp_acting::exactly::words(who);
        for word in GESTURES.iter().chain(&exact) {
            for seat in 0..interp_acting::sit::sits(who).len() {
                let w = calm(who);
                let mut a = Actor::new(who, 11, seat, &w);
                for n in 0..12 {
                    a.step(n, &w);
                }
                let s = Scene { number: Some(4), ..a.scene(2.0) };
                let score = gesture(word, &s).unwrap();
                let end = 12 + (score.len * 12.0) as i64 + 8;
                a.play(12, Rank::Deed, score);
                let mut worst: [(f32, i64); 8] = [(0.0, 0); 8];
                let mut before = a.pose;
                for n in 12..end {
                    a.step(n, &w);
                    let m = measure(&a, Some(&before));
                    before = a.pose;
                    let two = |v: [f32; 2]| v[0].max(v[1]);
                    let now = [
                        m.hands,
                        (0..2).filter(|s| !m.beside[*s]).map(|s| m.table[s]).fold(0.0, f32::max),
                        (0..2).filter(|s| m.beside[*s]).map(|s| m.table[s]).fold(0.0, f32::max),
                        two(m.body),
                        two(m.tip),
                        two(m.elbow),
                        two(m.bend),
                        two(m.short),
                    ];
                    for (o, x) in worst.iter_mut().zip(now) {
                        if x > o.0 {
                            *o = (x, n - 12);
                        }
                    }
                }
                let names = [
                    "hand in hand",
                    "in the table",
                    "in the edge",
                    "in the body",
                    "fingertip",
                    "elbow",
                    "wrist bent",
                    "too short",
                ];
                for ((name, most), (x, n)) in names.iter().zip(CLEAN).zip(worst) {
                    if x > most {
                        wrong.push(format!("{who:?} {word} from seat {seat}: {name} {x:.1} at print {n}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} things\n{}", wrong.len(), wrong.join("\n"));
}
/// Centimetres and degrees. Hands that lie in each other are soft, and one that slips between belly and board brushes
/// the edge. The two and a bit in the body is one print of a sleeve in a coat.
const CLEAN: [f32; 8] = [2.8, 1.0, 2.9, 2.3, 21.0, 20.0, 86.0, 0.5];
/// Somebody who sits there and has nothing to do.
fn calm(who: Who) -> Wish {
    Wish {
        base: mood(who, Mood::Patience),
        gaze: Gaze { at: At::Other, turn: 0.8 },
        mouth: None,
        alarm: 0.1,
        other: glam::vec3(if who == Who::Prisoner { 20.0 } else { -20.0 }, 28.0, 0.0),
        paper: glam::Vec3::ZERO,
    }
}

#[test]
fn faces_change_no_faster_than_a_print_can_carry() {
    let far = |a: &Pose, b: &Pose| {
        let (s, half) = (&STEP, 1.001);
        let pairs = [
            (a.frown, b.frown, s.frown),
            (a.jaw, b.jaw, s.jaw),
            (a.wide, b.wide, s.wide),
            (a.press, b.press, s.press),
            (a.pout, b.pout, s.pout),
            (a.breath, b.breath, s.breath),
            (a.twist, b.twist, s.twist),
            (a.lean[0], b.lean[0], s.lean[0]),
            (a.lean[1], b.lean[1], s.lean[1]),
            (a.neck[0], b.neck[0], s.neck[0]),
            (a.shoulder[0], b.shoulder[0], s.shoulder[0]),
            (a.shoulder[1], b.shoulder[1], s.shoulder[1]),
            (a.corner[0], b.corner[0], s.corner[0]),
            (a.brow_in[1], b.brow_in[1], s.brow_in[1]),
        ];
        pairs.iter().position(|(x, y, most)| (x - y).abs() > most * half)
    };
    for seed in 0..4 {
        let v = film(&everything(PRACTICE, seed), seed, seed as f32);
        for w in v.windows(2).filter(|w| w[1].0 == w[0].0 + 1) {
            for k in 0..2 {
                assert_eq!(far(&w[0].1[k], &w[1].1[k]), None, "night {seed}, print {}", w[1].0);
            }
        }
    }
}

#[test]
fn the_same_night_moves_the_same_way() {
    let text = everything(PRACTICE, 3);
    let (a, b) = (film(&text, 3, 1.0), film(&text, 3, 1.0));
    assert!(a.len() > 100 && a == b);
    // And another one does not.
    assert!(film(&text, 8, 1.0) != a);
}

/// One night shown on a slow screen and on a quick one.
#[test]
fn a_quicker_screen_shows_the_same_prints() {
    let night = Night::new(script(PRACTICE));
    let show = |rate: f64| {
        let mut a = Acting::new(4);
        let mut v = vec![];
        for n in 0..(rate * 9.0) as i64 {
            let t = n as f64 / rate;
            // The first moment is on for three seconds, then the player thinks.
            let (moment, since) = if t < 3.0 { (0, t) } else { (night.moments.len(), t - 3.0) };
            let f = a.at(&Now { night: &night, moment, since: since as f32, speech: None }, t);
            if v.last().is_none_or(|l: &(i64, [Pose; 2])| l.0 != f.print) {
                v.push((f.print, f.pose));
            }
        }
        v
    };
    let (slow, quick) = (show(24.0), show(144.0));
    assert_eq!(slow.len(), quick.len());
    assert!(slow == quick);
}

#[test]
fn a_saved_night_opens_where_it_was() {
    let mut night = Night::new(script(PRACTICE));
    for _ in 0..3 {
        let c = night.faithful().unwrap();
        night.choose(&c).unwrap();
    }
    let len = night.moments.len();
    let mut a = Acting::new(4);
    let f = a.at(&Now { night: &night, moment: len, since: 0.0, speech: None }, 50.0);
    assert_eq!(f.clock, night.moments[len - 1].clock as f32);
    assert_eq!(f.tape, night.tape);
    assert!(f.ink);
    night.prisoner.flags.push(INK_GONE.into());
    assert!(!a.at(&Now { night: &night, moment: len, since: 1.0, speech: None }, 51.0).ink);
}

/// Who waits without anybody asking anything of them holds still between two breaths.
#[test]
fn a_picture_of_two_people_waiting_is_mostly_still() {
    let night = Night::new(script(PRACTICE));
    let all = 12 * 120;
    for seed in 0..6 {
        let mut a = Acting::new(seed);
        let (mut still, mut run, mut rests) = (0, 0, 0);
        let mut was = None;
        for n in 0..all {
            let t = n as f64 / 12.0 + 0.01;
            let f = a.at(&Now { night: &night, moment: night.moments.len(), since: t as f32, speech: None }, t);
            // The steam goes its own way.
            let same = was.as_ref().is_some_and(|w| *w == (f.pose, f.things.clone()));
            was = Some((f.pose, f.things.clone()));
            run = if same { run + 1 } else { 0 };
            still += (run > 0) as i32;
            rests += (run == 11) as i32;
        }
        println!("seed {seed}: {still} of {all} prints are the one before, {rests} rests of a second");
        assert!(still * 100 >= all * 50 && still * 100 < all * 80, "seed {seed}: {still} of {all}");
        assert!(rests >= 9, "seed {seed}: a whole second of rest only {rests} times in two minutes");
    }
}

/// Everything of one moment, print by print.
struct Moment {
    what: Event,
    poses: Vec<[Pose; 2]>,
    /// Hands, head and shoulders in the room, for each of the two.
    marks: Vec<[[glam::Vec3; 4]; 2]>,
    doing: Vec<[Vec<String>; 2]>,
}
/// People who take their time over what they say.
fn long_winded() -> String {
    let more = [
        ("- Good evening.\n", "- Good evening, and sit wherever the chair does not wobble too much.\n"),
        ("- Where were you on Monday night?\n", "- Tell me again, and slowly, where you were on Monday night?\n"),
        ("- Whose goat was it?\n    ask", "- Before we go any further, whose goat was it that everybody saw?\n    ask"),
        ("- I was at the mill.\n", "- I was at the mill, because the wheel had stopped and nobody else would go.\n"),
        ("- I told her already.\n", "- I told her already, twice, and she wrote it down both times.\n"),
        ("- I ask the questions.\n", "- In this room I ask the questions, and you know that very well.\n"),
        ("- I will ask again.\n", "- I will ask again, as often as I have to, until the morning comes.\n"),
    ];
    more.iter().fold(PRACTICE.to_string(), |t, (a, b)| {
        assert!(t.contains(a), "{a}");
        t.replace(a, b)
    })
}
fn moments(text: &str, seed: u64) -> Vec<Moment> {
    let mut r = Rehearsal::new(script(text), PLAYERS[seed as usize % 5], seed, 0.0, false);
    let (mut all, mut print, mut moment): (Vec<Moment>, i64, usize) = (vec![], i64::MIN, usize::MAX);
    while let Some(f) = r.next() {
        if f.print == print {
            continue;
        }
        print = f.print;
        let pose = f.pose;
        let Some(m) = r.night.moments.get(r.moment) else { continue };
        if r.moment != moment {
            moment = r.moment;
            all.push(Moment { what: m.what.clone(), poses: vec![], marks: vec![], doing: vec![] });
        }
        let a = r.acting.actors().unwrap();
        let m = all.last_mut().unwrap();
        m.poses.push(pose);
        m.marks.push(a.map(|a| {
            let tip = |s: usize| a.hand_mat(s).transform_point3(glam::vec3(0.0, 0.0, 12.0));
            let head = |y: f32| a.skull().transform_point3(glam::vec3(0.0, y, 9.0));
            [tip(0), tip(1), head(0.0), head(-10.0)]
        }));
        m.doing.push(a.map(|a| a.playing()));
    }
    all
}

/// Without a sound, and without reading: it has to be plain from the picture who says it.
#[test]
fn whoever_speaks_moves_and_whoever_listens_does_not() {
    let text = long_winded();
    let (mut lines, mut loud, mut open) = (0, 0, 0);
    for seed in 0..16 {
        for m in moments(&text, seed) {
            let Event::Said { by, .. } = m.what else { continue };
            let k = (by == Who::Inspector) as usize;
            if m.poses.len() < 22 {
                continue;
            }
            // Something that was begun before is brought to an end.
            let free = |n: usize| m.doing[n][1 - k].iter().all(|p| p.starts_with("Idle"));
            let Some(from) = (6..m.poses.len()).find(|n| free(*n)).filter(|n| *n + 14 < m.poses.len()) else {
                continue;
            };
            let way = |k: usize, i: usize| {
                (from + 1..m.marks.len()).map(|n| m.marks[n][k][i].distance(m.marks[n - 1][k][i])).sum::<f32>()
            };
            let all = |k: usize| (0..4).map(|i| way(k, i)).sum::<f32>();
            lines += 1;
            loud += (all(k) < 1.5 * all(1 - k)) as u32;
            let hands = way(k, 0).max(way(k, 1));
            assert!(hands > 2.0, "night {seed}: {by:?} speaks for {} prints without a hand", m.poses.len());
            open += m.poses[from..].iter().filter(|p| p[1 - k].jaw > 0.06).count();
        }
    }
    assert!(lines > 40, "only {lines} lines");
    assert!(loud * 20 <= lines, "in {loud} of {lines} lines the listener moves as much as the speaker");
    assert!(open < 12, "the listener's mouth is open in {open} prints");
}

/// You speak to one of them. That one faces you, the other one does not.
#[test]
fn it_shows_whom_you_speak_to() {
    let (mut good, mut all) = (0, 0);
    // Told in a voice, for as long as it takes to say it.
    let text = long_winded();
    for seed in 0..10 {
        for m in moments(&text, seed) {
            let Event::Told { to, pieces, .. } = &m.what else { continue };
            // While you speak. Afterwards they look at each other.
            let words = 0.5 + pieces.iter().map(|p| p.beats).sum::<u32>() as f32 * 0.03;
            // His head turns to you one way, hers the other.
            let out = |p: &[Pose; 2]| if *to == Who::Prisoner { [-p[0].yaw, p[1].yaw] } else { [p[1].yaw, -p[0].yaw] };
            for p in m.poses.iter().take((words * 12.0) as usize).skip(8) {
                let [he, other] = out(p);
                all += 1;
                good += (he - other > 25.0) as u32;
            }
        }
    }
    assert!(all > 150, "only {all} prints");
    assert!(good * 100 > all * 80, "in {good} of {all} prints one can tell whom you speak to");
}

/// What they think of what you said is the thing the player has to see, even one who clicks on at once.
#[test]
fn doubt_is_seen_before_anything_else() {
    let mut seen = 0;
    for seed in 0..12 {
        let hurry = [0.0, 1.0, 4.0][seed as usize % 3];
        let player = PLAYERS[seed as usize / 3 % 5];
        let mut r = Rehearsal::new(script(&everything(PRACTICE, seed)), player, seed, hurry, false);
        let mut now: [Option<(i64, u32)>; 2] = [None; 2];
        let mut last = i64::MIN;
        while let Some(f) = r.next() {
            if f.print == last {
                continue;
            }
            last = f.print;
            let pose = f.pose;
            // From wherever the body is turned to: she may be at the stove.
            let turned: [bool; 2] = std::array::from_fn(|k| {
                let spec = &r.acting.actors().unwrap()[k].p.spec;
                spec.bearing(&pose[k], interp_acting::room::YOU)[0].abs() < 25.0
            });
            let on = r.acting.doubting();
            assert!(!(on == [true; 2] && now == [None; 2]), "night {seed}, print {last}: both at once, like twins");
            for (k, on) in on.into_iter().enumerate() {
                let a = r.acting.actors().unwrap()[k];
                match (&mut now[k], on) {
                    (Some((_, n)), true) => *n += turned[k] as u32,
                    (None, true) => now[k] = Some((last, turned[k] as u32)),
                    (Some((from, n)), false) => {
                        assert!(*n >= 8, "night {seed}, print {from}: {:?} looks at you for {n} prints", a.p.who);
                        seen += 1;
                        now[k] = None;
                    }
                    _ => {}
                }
                assert!(
                    !on || a.playing().iter().all(|p| !p.contains("Deed 0.0")),
                    "night {seed}, print {last}: {:?}",
                    a.playing()
                );
            }
        }
    }
    assert!(seen > 14, "only {seen} doubts");
}

/// Eyes first, then the head.
#[test]
fn a_glance_begins_with_the_eyes() {
    for who in [Who::Prisoner, Who::Inspector] {
        let w = Wish {
            base: mood(who, Mood::Patience),
            gaze: Gaze { at: At::Other, turn: 0.9 },
            mouth: None,
            alarm: 0.1,
            other: glam::vec3(if who == Who::Prisoner { 20.0 } else { -20.0 }, 28.0, 0.0),
            paper: glam::Vec3::ZERO,
        };
        let mut a = Actor::new(who, 3, 0, &w);
        for n in 0..20 {
            a.step(n, &w);
        }
        let before = a.pose;
        let s = a.scene(0.0);
        a.play(20, Rank::Answer, gesture("stare", &s).unwrap());
        a.step(20, &w);
        let (eyes, head) = ((a.pose.gaze[0] - before.gaze[0]).abs(), (a.pose.yaw - before.yaw).abs());
        assert!(eyes > 12.0 && head < 12.0, "{who:?}: eyes {eyes:.0}, head {head:.0}");
        for n in 21..40 {
            a.step(n, &w);
        }
        assert!((a.pose.yaw - before.yaw).abs() > 25.0, "{who:?} never turns to you");
        assert!(a.pose.gaze[0].abs() < 12.0);
    }
}

/// The moods can be told apart by numbers, too, and none of them is at the end of what a face can do.
#[test]
fn feelings_change_the_body() {
    use interp_acting::rest::heart;
    let mut n = Night::new(script(PRACTICE));
    let calm = heart(&n.prisoner, Who::Prisoner, 9).look(Who::Prisoner);
    n.prisoner.feel(Feel::Fear, 6, 1);
    let afraid = heart(&n.prisoner, Who::Prisoner, 9).look(Who::Prisoner);
    assert!(afraid.shoulder[0] > calm.shoulder[0] + 2.0);
    // It is not there before it happened.
    assert!(heart(&n.prisoner, Who::Prisoner, 1).look(Who::Prisoner) == calm);
    n.inspector.feel(Feel::Tired, 7, 1);
    let tired: Look = heart(&n.inspector, Who::Inspector, 9).look(Who::Inspector);
    assert!(tired.lean[0] > calm.lean[0] + 4.0);
}

/// A paper that is pushed across is in a hand until it lies where the room keeps it, and there is only one of it.
#[test]
fn a_paper_lands_where_it_stays() {
    // One with the word for it, one without.
    let text = format!(
        "{PRACTICE}\npaper letter \"a letter\"\n  known prisoner\n  - Monday.\n    claim where(tam, monday) = mill\n\n\
         beat x.one\n  by inspector\n  does slide\n  text .\n  shows report\n\n\
         beat x.two\n  by prisoner\n  text .\n  shows letter\n"
    );
    let mut landed = 0;
    for seed in 0..8 {
        let mut r = Rehearsal::new(script(&text), PLAYERS[seed as usize % 5], seed, 0.0, false);
        let mut before: Vec<(interp_stage::Thing, glam::Mat4)> = vec![];
        let mut moving = 0;
        while let Some(f) = r.next() {
            for (t, at) in &before {
                let Some((_, now)) = f.laid.iter().find(|l| l.0 == *t) else {
                    panic!("night {seed}: {t:?} is gone");
                };
                let jump = [glam::vec3(-7.0, 0.0, 5.0), glam::vec3(7.0, 0.0, 5.0)]
                    .map(|c| now.transform_point3(c).distance(at.transform_point3(c)));
                let jump = jump[0].max(jump[1]);
                let (a, b) = (at.w_axis, now.w_axis);
                assert!(jump < 14.0, "night {seed} print {}: {t:?} jumps {jump:.1} from {a:.1} to {b:.1}", f.print);
                if jump > 0.0 {
                    moving = 1;
                } else {
                    landed += moving;
                    moving = 0;
                }
            }
            before = f.laid.clone();
        }
        for (t, at) in before {
            assert_eq!(at, interp_acting::laid::place(t), "night {seed}: {t:?} is not where it belongs");
        }
    }
    assert!(landed >= 16, "only {landed} things");
}

/// Everything that is written. Failures name a number, never a word of it: whoever reads a log may want to play.
fn written() -> Arc<Script> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut files: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into(), std::fs::read_to_string(&p).unwrap()))
        .collect();
    files.sort();
    let pairs: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let (script, problems) = parse(&pairs);
    assert!(problems.is_empty(), "{} problems in the writing", problems.len());
    Arc::new(script)
}

/// The nights that people will play, asked for as the game asks.
#[test]
fn every_written_night_is_played() {
    let script = written();
    for (n, b) in script.beats.iter().enumerate() {
        assert!(b.does.is_empty() || GESTURES.contains(&b.does.as_str()), "nobody knows how to do what beat {n} says");
    }
    let run = |seeds: std::ops::Range<u64>| {
        let (mut things, mut late) = (0, 0);
        for seed in seeds {
            let mut r = Rehearsal::new(script.clone(), PLAYERS[seed as usize % 5], seed, 1.0, false);
            while r.next().is_some() {}
            let night = &r.night;
            // As the game asks: at any time, clicked ahead, and once or twice opened from a file.
            let mut a = Acting::new(seed);
            for m in 0..=night.moments.len() {
                let long = if m % 7 == 0 { 40 } else { 3 + (m as i32 * 5) % 11 };
                for n in 0..long {
                    let v = a.view(&Now { night, moment: m, since: n as f32 * 0.083, speech: None });
                    assert!(v.people.iter().all(|p| p.yaw.is_finite() && p.arm.iter().all(|a| a.wrist.is_finite())));
                    assert!(v.room.minutes >= 18.0 * 60.0 && v.room.lines < 8.0);
                    late += v.room.tower as u32;
                }
                if m % 40 == 39 && m < night.moments.len() {
                    a = Acting::new(seed);
                }
            }
            things += a.last().unwrap().laid.len();
        }
        (things, late)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..3).map(|t| s.spawn(move || run(t * 4..t * 4 + 4))).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(all.iter().map(|a| a.0).sum::<usize>() >= 24, "nothing is ever put on the table");
    assert!(all.iter().any(|a| a.1 > 0), "the lamp on the tower never goes on");
}

/// Whatever somebody was doing when they begin to speak comes to its end over the first words: nobody can tell who
/// speaks from a face that is still in a notebook. And while she speaks her pencil is not on the paper.
#[test]
fn whoever_speaks_leaves_what_they_were_doing() {
    let script = written();
    let run = |seed: u64| {
        let mut r =
            Rehearsal::new(script.clone(), PLAYERS[seed as usize % 5], seed, [0.0, 2.0][seed as usize % 2], false);
        let (mut last, mut on, mut from, mut seen, mut wrong) = (0, usize::MAX, 0, 0, vec![]);
        let mut held = [0; 2];
        while let Some(f) = r.next() {
            if f.print == last {
                continue;
            }
            last = f.print;
            for (h, a) in held.iter_mut().zip(r.acting.actors().unwrap()) {
                *h = if a.holding() { last } else { *h };
            }
            if on != r.moment {
                (on, from) = (r.moment, last);
            }
            let Some(Event::Said { by, .. }) = r.night.moments.get(on).map(|m| &m.what) else { continue };
            let t = (last - from) as f32 / 12.0;
            let words = r.acting.speaking()[(*by == Who::Inspector) as usize];
            if t < 1.0 || !words {
                continue;
            }
            seen += 1;
            let a = r.acting.actors().unwrap()[(*by == Who::Inspector) as usize];
            for p in a.playing().iter().filter(|p| p.contains("Deed") && !p.contains("gone")) {
                let since: f32 = p.split("Deed ").nth(1).unwrap().parse().unwrap();
                let turns = ["back", "hurries"].iter().any(|w| p.starts_with(w));
                if since > t + 0.2 && !turns && last > held[(*by == Who::Inspector) as usize] + 1 {
                    wrong.push(format!("night {seed}, moment {on}, {t:.1} s: {p}"));
                }
            }
            let up = a.pencil_line().0.y;
            if a.pencil && up < 2.0 && a.playing().iter().all(|p| p.starts_with("Talk")) {
                wrong.push(format!("night {seed}, moment {on}, {t:.1} s: the pencil is {up:.1} above the paper"));
            }
        }
        (seen, wrong)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..3).map(|t| s.spawn(move || [run(t), run(t + 3)])).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let wrong: Vec<_> = all.iter().flat_map(|a| a.1.clone()).collect();
    assert!(wrong.is_empty(), "{} things\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    assert!(all.iter().map(|a| a.0).sum::<i32>() > 2000);
}

/// How something is said can be seen from across a room: any two tones differ in at least three things, and one of them
/// is not in the face.
#[test]
fn every_tone_has_a_body_of_its_own() {
    use interp_acting::talk;
    const TONES: [Tone; 10] = [
        Tone::Plain,
        Tone::Gentle,
        Tone::Cold,
        Tone::Hard,
        Tone::Pleading,
        Tone::Bitter,
        Tone::Warm,
        Tone::Afraid,
        Tone::Mocking,
        Tone::Formal,
    ];
    for who in [Who::Prisoner, Who::Inspector] {
        let seen = TONES.map(|tone| {
            let words = "It rained all morning, and the bread was late again. I waited, like everybody else.".into();
            let live = Live { words, tone, beats: 66, ..plain() };
            let w = Wish { gaze: talk::facing(tone), ..calm(who) };
            let mut a = Actor::new(who, 3, 0, &w);
            for n in 0..12 {
                a.step(n, &w);
            }
            let plan = talk::plan(&[&live], None, |_| false);
            let sit = a.sits[0];
            let score = talk::talk(who, &[&live], &plan, &sit, 0.2, &mut interp_acting::dice::Dice::new(5));
            a.play(12, Rank::Talk, score);
            let (from, to) = (18, 12 + (plan.seconds * 12.0) as i64);
            let mut sum = [0.0f32; 10];
            for n in 12..to {
                let p = *a.step(n, &w);
                let two = |x: [f32; 2]| (x[0] + x[1]) * 0.5;
                // Each as many as it takes to be seen.
                let x = [
                    p.roll / 4.0,
                    (p.pitch + p.neck[0]) / 5.0,
                    p.lean[0] / 3.0,
                    (p.yaw + p.twist) / 8.0,
                    two(p.shoulder) / 2.5,
                    a.pose.arm.iter().map(|a| a.wrist.y).fold(0.0, f32::max) / 4.0,
                    two(p.brow_in) / 0.5,
                    (p.brow_out[0] - p.brow_out[1]).abs() / 0.6,
                    two(p.lid) / 0.22,
                    two(p.corner) / 0.4,
                ];
                if n >= from {
                    for (s, x) in sum.iter_mut().zip(x) {
                        *s += x / (to - from) as f32;
                    }
                }
            }
            sum
        });
        for i in 0..TONES.len() {
            for j in 0..i {
                let far = |k: usize| (seen[i][k] - seen[j][k]).abs();
                let (all, body) =
                    ((0..10).filter(|k| far(*k) >= 1.0).count(), (0..6).filter(|k| far(*k) >= 1.0).count());
                let most = (0..10).map(far).sum::<f32>();
                println!("{who:?} {:?} {:?}: {all} {body} {most:.1}", TONES[j], TONES[i]);
                assert!(
                    all >= 3 && body >= 1,
                    "{who:?}: {:?} and {:?} look alike: {:.1?} {:.1?}",
                    TONES[j],
                    TONES[i],
                    seen[j],
                    seen[i]
                );
            }
        }
    }
}
fn plain() -> Live {
    Live {
        words: String::new(),
        means: vec![],
        tone: Tone::Plain,
        shows: vec![],
        feels: vec![],
        yes: None,
        names: vec![],
        beats: 0,
        honest: true,
        flags: vec![],
        settles: vec![],
    }
}

/// Whoever turns their back shows it for as long as the night says so: while the other one whispers, while the player
/// thinks for minutes, however fast somebody clicks, and in a night that is opened there. The water runs until the
/// night turns them round again.
#[test]
fn a_back_that_is_turned_stays_turned() {
    let script = written();
    let back = |night: &Night, upto: usize| {
        let turn = |m: &interp_sim::Moment| -> Option<bool> {
            let Event::Did { beat, who: Who::Inspector, .. } = m.what else { return None };
            let b = &night.script().beats[beat];
            let then = &b.of.map_or(b, |p| &night.script().beats[p]).then;
            then.iter().find_map(|e| if let Effect::Turn { away } = e { Some(*away) } else { None })
        };
        night.moments.iter().take(upto + 1).filter_map(turn).last().unwrap_or(false)
    };
    let run = |seed: u64| {
        let hurry = [0.0, 0.5, 3.0][seed as usize % 3];
        let mut r = Rehearsal::new(script.clone(), PLAYERS[seed as usize % 5], seed, hurry, false);
        let (mut since, mut last, mut before) = ((false, 0), 0, None::<[Pose; 2]>);
        let (mut seen, mut opened, mut wrong) = (0, 0, vec![]);
        while let Some(f) = r.next() {
            if f.print == last {
                continue;
            }
            let (print, pose, water, stands) = (f.print, f.pose, f.water, f.on_stove);
            last = print;
            let away = back(&r.night, r.moment);
            if away != since.0 {
                since = (away, print);
            }
            let (now, long) = (pose[1].twist.abs(), print - since.1);
            let mut no = |ok: bool, what: &str| {
                if !ok {
                    wrong.push(format!("night {seed}, moment {}, {long} prints after: {what}", r.moment));
                }
            };
            if away {
                seen += 1;
                no(long < 18 || now > 110.0, "she is not turned");
                no(long < 38 || water, "the water does not run");
                no(long < 18 || !stands, "the kettle is on the stove");
                if r.moment == r.night.moments.len() && opened < 3 {
                    opened += 1;
                    let mut late = Acting::new(seed);
                    for s in [0.0, 0.3, 9.0, 60.0, 61.0, 600.0] {
                        let v = late.view(&Now { night: &r.night, moment: r.moment, since: s, speech: None });
                        let (now, here) =
                            (v.people[1].twist.abs(), v.room.things[interp_stage::Thing::Kettle as usize]);
                        no(now > 110.0 && late.water() && !late.on_stove(), "a night opened there shows her face");
                        let far = here.unwrap().at.w_axis.truncate().distance(interp_acting::room::KETTLE);
                        no(far > 15.0, "the kettle is on the stove and not");
                    }
                }
            } else if since.1 > 0 {
                no(long < 48 || now < 60.0, "she does not come back");
                no(!(24..70).contains(&long) || !water, "the water still runs");
                no(!(24..48).contains(&long) || stands, "the kettle is not on the stove");
            }
            // And none of it jumps or goes through anybody.
            if since.1 > 0 && (away || long < 70) || r.acting.actors().unwrap()[1].away {
                let a = r.acting.actors().unwrap()[1];
                let m = measure(a, before.as_ref().map(|b| &b[1]));
                let two = |x: [f32; 2]| x[0].max(x[1]);
                for (what, x, most) in [
                    ("hand in hand", m.hands, 2.7),
                    ("head", m.head, 28.0),
                    ("in the table", two(m.table), 3.0),
                    ("in the body", two(m.body), 2.2),
                    ("wrist", two(m.wrist), 12.6),
                    ("fingertip", two(m.tip), 22.0),
                    ("elbow", two(m.elbow), 20.0),
                    ("bend", two(m.bend), 88.0),
                    ("too short", two(m.short), 0.6),
                ] {
                    no(x <= most, &format!("{what} {x:.1} {:?} {:?} {:?}", a.playing(), m.bend, m.body));
                }
            }
            before = Some(pose);
        }
        (seen, opened, wrong)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..3).map(|t| s.spawn(move || [0, 1, 2].map(|k| run(t + 3 * k)))).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let wrong: Vec<_> = all.iter().flat_map(|a| a.2.clone()).collect();
    assert!(wrong.is_empty(), "{} things\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    assert!(all.iter().map(|a| a.0).sum::<i32>() > 200 && all.iter().map(|a| a.1).sum::<i32>() >= 5);
}

/// Everything the game does with the one way in.
#[test]
fn it_can_be_paused_left_and_opened_again() {
    let mut night = Night::new(script(&everything(PRACTICE, 3)));
    let mut d = players::Dice::new(8);
    while night.current.is_some() && night.moments.len() < 60 {
        let c = players::choose(PLAYERS[1], &night, &mut d);
        night.choose(&c).unwrap();
    }
    let now = |moment: usize, since: f32| Now { night: &night, moment, since, speech: None };
    let fresh = |moment: usize, since: f32| Acting::new(4).view(&now(moment, since)).clone();
    let mut a = Acting::new(4);
    // It goes on by itself, and while the time stands still nothing moves.
    let mut seen = vec![];
    for n in 0..80 {
        let v = a.view(&now(3, n as f32 / 30.0)).clone();
        assert_eq!(v, *a.view(&now(3, n as f32 / 30.0)), "it moves during a pause");
        if seen.last() != Some(&v) {
            seen.push(v);
        }
    }
    assert!((10..=34).contains(&seen.len()), "{} pictures in 2.7 s", seen.len());
    // Clicking on, one after the other: nobody jumps.
    let mut was = a.view(&now(3, 2.7)).clone();
    for m in 4..14 {
        for n in 0..6 {
            let v = a.view(&now(m, n as f32 / 12.0)).clone();
            for k in 0..2 {
                let far = (0..2).map(|s| v.people[k].arm[s].wrist.distance(was.people[k].arm[s].wrist));
                assert!(far.fold(0.0, f32::max) < 12.6, "a hand jumps in moment {m}");
            }
            was = v;
        }
    }
    // Far ahead, back, and to where the player has to choose: the same as if it had been opened there.
    for (m, t) in [(50, 0.0), (7, 0.4), (night.moments.len(), 3.0), (7, 0.4), (7, 0.1)] {
        assert_eq!(*a.view(&now(m, t)), fresh(m, t), "moment {m} does not open the same way twice");
    }
    // Another night with as many moments: nobody has to say so.
    let mut other = Night::new(script(&everything(PRACTICE, 3)));
    let mut d = players::Dice::new(21);
    while other.current.is_some() && other.moments.len() < 60 {
        let c = players::choose(PLAYERS[3], &other, &mut d);
        other.choose(&c).unwrap();
    }
    let then = Now { night: &other, moment: 40, since: 1.0, speech: None };
    a.view(&now(40, 0.5));
    assert_eq!(*a.view(&then), *Acting::new(4).view(&then));
    // Nonsense for a time or a number does no harm.
    a.view(&now(9999, f32::NAN));
    a.view(&now(9999, -4.0));
    a.view(&now(9999, 1e9));
    let v = a.view(&now(9999, 1e9 + 1000.0));
    assert!(v.people.iter().all(|p| p.yaw.is_finite()));
}

/// The same things lie on the table whether somebody watched them come or not.
#[test]
fn a_table_is_laid_the_same_way_for_those_who_come_late() {
    let text = format!("{PRACTICE}\nbeat x.one\n  by inspector\n  does slide\n  text .\n  shows report\n");
    let mut r = Rehearsal::new(script(&everything(&text, 2)), PLAYERS[0], 5, 0.4, false);
    while r.next().is_some() {}
    let end = Now { night: &r.night, moment: r.night.moments.len(), since: 9.0, speech: None };
    let late = Acting::new(5).view(&end).clone();
    let last = r.acting.last().unwrap();
    assert!(!last.laid.is_empty());
    for (t, at) in &last.laid {
        assert_eq!(late.room.things[*t as usize].map(|p| p.at), Some(*at), "{t:?}");
    }
    assert_eq!(late.room.lines, last.lines % 8.0);
    assert_eq!((late.room.minutes, late.room.recording), (last.clock, last.tape));
}

/// What comes out of the kettle ends in the cup, from every seat.
#[test]
fn nobody_pours_beside_the_cup() {
    use interp_acting::{room, things::Kind};
    for who in [Who::Prisoner, Who::Inspector] {
        for seat in 0..interp_acting::sit::sits(who).len() {
            let w = calm(who);
            let mut a = Actor::new(who, 3, seat, &w);
            for n in 0..10 {
                a.step(n, &w);
            }
            let s = a.scene(2.0);
            a.perform(10, "pour", &s);
            let mut pouring = 0;
            for n in 10..130 {
                a.step(n, &w);
                let Some(k) = a.things().into_iter().find(|t| t.kind == Kind::Kettle) else { continue };
                // Tipped so far that the spout points down.
                if k.at.y_axis.y > 0.66 {
                    continue;
                }
                pouring += 1;
                let d = k.at.transform_point3(room::SPOUT) - room::cup(who);
                let (r, h) = room::cup_size(who);
                assert!(d.x.hypot(d.z) < r, "{who:?} from seat {seat} pours {:.1} beside the middle", d.x.hypot(d.z));
                assert!(d.y > h - 0.5 && d.y < h + 6.0, "{who:?} from seat {seat} pours from {:.1} above", d.y - h);
            }
            assert!(pouring >= 12, "{who:?} from seat {seat} pours for {pouring} prints");
        }
    }
}

/// The key of the recorder is heard two thirds of a second after she begins: her finger is on it then, with a pencil
/// in the hand and without, however she sat.
#[test]
fn a_finger_is_on_the_key_when_it_clicks() {
    let who = Who::Inspector;
    let w = Wish {
        base: mood(who, Mood::Patience),
        gaze: Gaze { at: At::Other, turn: 0.8 },
        mouth: None,
        alarm: 0.1,
        other: glam::vec3(-20.0, 28.0, 0.0),
        paper: glam::Vec3::ZERO,
    };
    for (seed, pencil) in (0..6).flat_map(|s| [(s, false), (s, true)]) {
        let mut a = Actor::new(who, seed, 0, &w);
        a.pencil = pencil;
        for n in 0..12 {
            a.step(n, &w);
        }
        let s = a.scene(2.0);
        assert_eq!(s.pencil, pencil);
        a.perform(12, "tape", &s);
        for n in 12..24 {
            a.step(n, &w);
            // The last print before the click, the one with it and the one after.
            if (19..=21).contains(&n) {
                let (m, k) = (a.hand_mat(0), interp_acting::room::tape_knob());
                let sticks = interp_stage::rig::hand_sticks(&a.p.spec.hand, &a.limb(0).hand.pose);
                let d = sticks.iter().map(|x| x.moved(&m).to(k)).fold(f32::MAX, f32::min);
                assert!(d < 1.6, "seed {seed}, pencil {pencil}: {d:.1} from the key at print {}", n - 12);
            }
        }
    }
}

/// A hand that is held out is still out while somebody thinks for half a minute, and is taken back when its owner speaks
/// or has had enough of it.
#[test]
fn a_hand_held_out_stays_out() {
    for (who, word, side) in [(Who::Prisoner, "reaches", 1), (Who::Prisoner, "ear", 1), (Who::Inspector, "hovers", 0)] {
        let w = Wish {
            base: mood(who, Mood::Patience),
            gaze: Gaze { at: At::You, turn: 0.8 },
            mouth: None,
            alarm: 0.1,
            other: glam::vec3(if who == Who::Prisoner { 20.0 } else { -20.0 }, 28.0, 0.0),
            paper: glam::Vec3::ZERO,
        };
        for speaks in [true, false] {
            let mut a = Actor::new(who, 2, 0, &w);
            (0..12).for_each(|n| {
                a.step(n, &w);
            });
            let home = a.hand_mat(side).w_axis;
            let s = a.scene(2.0);
            a.perform(12, word, &s);
            let mut far = |from: i64, to: i64| {
                (from..to)
                    .map(|n| {
                        a.step(n, &w);
                        a.hand_mat(side).w_axis.distance(home)
                    })
                    .fold(f32::MAX, f32::min)
            };
            far(12, 48);
            let out = far(48, 48 + 30 * 12);
            assert!(out > 3.0, "{word}: {out:.1} from where it lay");
            if speaks {
                a.let_go();
            }
            let end = 48 + if speaks { 34 * 12 } else { 52 * 12 };
            (48 + 30 * 12..end).for_each(|n| {
                a.step(n, &w);
            });
            assert!(!a.plays(word), "{word} goes on, speaks {speaks}");
        }
    }
}

/// Fingers get to what they are there for.
#[test]
fn hands_reach_what_they_touch() {
    use glam::{Vec3, vec3};
    use interp_acting::{room, things::Kind};
    use interp_stage::rig::hand_sticks;
    let run = |who: Who, word: &str, far: &dyn Fn(&Actor, usize) -> f32| {
        let w = Wish {
            base: mood(who, Mood::Patience),
            gaze: Gaze { at: At::Other, turn: 0.8 },
            mouth: None,
            alarm: 0.1,
            other: vec3(if who == Who::Prisoner { 20.0 } else { -20.0 }, 28.0, 0.0),
            paper: Vec3::ZERO,
        };
        let mut a = Actor::new(who, 3, 0, &w);
        for n in 0..10 {
            a.step(n, &w);
        }
        let s = a.scene(2.0);
        a.perform(10, word, &s);
        let mut near = f32::MAX;
        for n in 10..90 {
            a.step(n, &w);
            near = near.min((0..2).map(|s| far(&a, s)).fold(f32::MAX, f32::min));
        }
        near
    };
    // From the skin of a hand to a place in the room.
    let skin = |a: &Actor, side: usize, to: Vec3| {
        let m = a.hand_mat(side);
        let sticks = hand_sticks(&a.p.spec.hand, &a.limb(side).hand.pose);
        sticks.iter().map(|s| s.moved(&m).to(to)).fold(f32::MAX, f32::min)
    };
    let mut wrong = vec![];
    let mut check = |who: Who, word: &str, most: f32, far: &dyn Fn(&Actor, usize) -> f32| {
        let d = run(who, word, far);
        println!("{who:?} {word}: {d:.1}");
        if d > most {
            wrong.push(format!("{who:?} {word}: {d:.1}"));
        }
    };
    for who in [Who::Prisoner, Who::Inspector] {
        let head = |a: &Actor, p: Vec3| a.skull().transform_point3(p);
        check(who, "rub_eyes", 2.0, &|a, s| skin(a, s, head(a, vec3(0.0, 0.5, 9.5))));
        check(who, "cover_face", 2.0, &|a, s| skin(a, s, head(a, vec3(0.0, 0.5, 9.5))));
        check(who, "touch_chin", 2.0, &|a, s| skin(a, s, head(a, vec3(0.0, -10.5, 8.0))));
        let cup = if who == Who::Prisoner { Kind::CupHis } else { Kind::CupHers };
        check(who, "drink", 1.5, &|a, s| {
            let Some(c) = a.things().into_iter().find(|t| t.kind == cup) else { return 99.0 };
            // In the hand, and its rim at the lips.
            let (r, h) = room::cup_size(who);
            let lips = c.at.inverse().transform_point3(head(a, vec3(0.0, -6.7, 9.0)));
            let rim = vec3(lips.x.hypot(lips.z) - r, lips.y - h, 0.0).length();
            rim.max(skin(a, s, c.at.transform_point3(vec3(0.0, h * 0.5, 0.0))) - r)
        });
    }
    // The lamp is not his: he breathes into his hands.
    check(Who::Prisoner, "warm_hands", 6.0, &|a, s| skin(a, s, a.skull().transform_point3(vec3(0.0, -6.7, 9.0))));
    let her = Who::Inspector;
    check(her, "tape", 1.0, &|a, s| skin(a, s, room::tape_knob()));
    let palm = |a: &Actor, s: usize| a.hand_mat(s).transform_point3(vec3(0.0, -1.2, 5.0));
    // Under it, not in it: near enough for both to feel it.
    check(her, "warm_hands", 12.5, &|a, s| room::lamp(palm(a, s)).max(palm(a, 1 - s).y - 41.0));
    check(her, "note", 0.4, &|a, _| {
        let tip = a.pencil_line().0;
        (0..200).map(|n| tip.distance(room::pad_at(2.0 + n as f32 / 200.0))).fold(f32::MAX, f32::min)
    });
    assert!(wrong.is_empty(), "{wrong:?}");
}
