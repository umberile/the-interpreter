//! Looks at the acting: strips of prints side by side.
//!
//! `view gestures OUT.png him|her WORD...`  eight keys of each gesture in a row, or `KEYS`; `TABLE=bread,letter` lays
//!   something on the table first
//! `view page OUT.png him|her FROM TO`  every sentence of the content files at the moment it is on the page (`WHEN=0.5,1.5`), or
//!   `ONLY=a few words|a few words of another`
//! `view late - NIGHTS`  how long after a sentence what it says is begun
//! `view spoken - NIGHTS`  whether it can be seen who speaks, second by second
//! `view prints OUT.png him|her WORD FROM TO`  every print between two moments of a gesture
//! `view night OUT.png FROM TO`  every `STEP`-th print of a night by itself (`SEED`, `HURRY`, `VOICE`, `CONTENT`)
//!   with `AT=word|item|text|doubt` FROM and TO are counted from there, and with `OPEN=1` the next turn of the player
//!   is opened from a file: after 0, 0.1, 0.5, 1, 2, 4, 8, 12, 30, 60, 61 and 600 seconds
//! `view moods OUT.png`  the six states
//! `view sits OUT.png him|her`  the seven ways to sit
//! `view tones OUT.png him|her [TONE...]`  somebody speaking, a row for each tone
//! `view table OUT.png [Name,x,z,turn,height...]`  what lies on the table
//! `view blind DIR SEED`  moments of nights in a shuffled order, for somebody who has not seen them: write down what
//!   you see on the sheets and open `key_moments.txt` after that
//! `view blindtones DIR him|her SEED`  the same words in all ten tones, shuffled; `key_tones.txt` says which is which
//! `view blindlines DIR him|her SEED`  the same for lines as they come in nights; `key_lines.txt`
//! `view blindshown DIR him|her SEED`  the same for what is marked inside of lines: anger, pointing, laughing...
//! `view numbers - him|her`, `view nights - COUNT`  what is wrong with them, in centimetres
//! `view cost`  how long a print takes
//! Set `COLS` for the number of cells in a row, `CELL` for the width of a cell and `CUT=l,r,b,t` for another piece of the picture.

mod blind;
mod draw;

use draw::*;
use glam::*;
use interp_acting::actor::*;
use interp_acting::gestures::gesture;
use interp_acting::hold::Person;
use interp_acting::laid::Push;
use interp_acting::look::*;
use interp_acting::measure;
use interp_acting::rehearse::*;
use interp_acting::room;
use interp_acting::score::*;
use interp_acting::talk;
use interp_acting::things::Thing;
use interp_acting::view;
use interp_acting::{Acting, Now};
use interp_sim::*;
use interp_stage::chr::Pose;
use std::sync::Arc;

fn wish(who: Who) -> Wish {
    let other = if who == Who::Prisoner { vec3(20.0, 28.0, 0.0) } else { vec3(-20.0, 28.0, 0.0) };
    let paper = if who == Who::Prisoner { vec3(1.0, 0.5, 9.0) } else { room::pad_at(1.4) };
    Wish {
        base: mood(who, Mood::Patience),
        gaze: Gaze { at: At::Other, turn: 0.75 },
        mouth: None,
        alarm: 0.1,
        other,
        paper,
    }
}

/// A picture of somebody outside of a night.
fn seen(people: [Pose; 2], things: &[Thing]) -> interp_stage::View {
    let mut room = view::bare();
    (room.minutes, room.lines) = (1427.0, 2.0);
    // Something to look into and something to square: TABLE=soup,receipt
    for t in std::env::var("TABLE").unwrap_or_default().split(',') {
        let t = match t {
            "soup" => interp_stage::Thing::Soup,
            "receipt" => interp_stage::Thing::Receipt,
            "letter" => interp_stage::Thing::Letter,
            _ => continue,
        };
        room.put_at(t, interp_acting::laid::place(t));
    }
    view::put(&mut room, things);
    interp_stage::View { people, holds: Default::default(), room }
}

/// One gesture from rest to rest: every print of it.
fn run(who: Who, word: &str, sit: usize) -> (f32, Vec<(Pose, Vec<Thing>)>) {
    let w = wish(who);
    let mut a = Actor::new(who, 7, sit, &w);
    for n in 0..12 {
        a.step(n, &w);
    }
    let mut s = a.scene(2.0);
    // `slide:cup`, `slide:you` and `slide:water` move something that stands there; `count:4` shows four fingers.
    let (word, how) = word.split_once(':').unwrap_or((word, ""));
    s.number = how.parse().ok();
    if ["cup", "you", "water"].contains(&how) {
        use interp_stage::Thing::*;
        let what = if (how == "water") != (who == Who::Prisoner) { Water } else { ChippedCup };
        let from = interp_acting::laid::place(what);
        let k = if who == Who::Prisoner { 1.0 } else { -1.0 };
        let d = if how == "you" { vec3(4.5 * k, 0.0, 15.0) } else { vec3(3.0 * k, 0.0, 7.0) };
        s.push = Push { what, from: Some(from), to: Mat4::from_translation(d) * from, under: None, stays: false };
    }
    // `doubt` is no word for the content files: it is what a face does by itself.
    let score = if word == "doubt" { Some(interp_acting::night::suspicion(who, 1.0)) } else { gesture(word, &s) };
    let score = score.unwrap_or_else(|| panic!("no gesture {word}"));
    let len = score.len;
    a.play(12, Rank::Deed, score);
    let mut v = vec![];
    for n in 12..12 + (len * PRINTS) as i64 + 6 {
        a.step(n, &w);
        v.push((a.pose, a.things()));
    }
    (len, v)
}

/// The worst of every gesture in numbers.
fn numbers(who: Who, words: &[String], sits: std::ops::Range<usize>) {
    let w = wish(who);
    println!("{:12} sit  table  body hands | tip   wrist short bend sleeve sunk head elbow | not there", "");
    for word in words {
        for sit in sits.clone() {
            let mut a = Actor::new(who, 7, sit, &w);
            for n in 0..12 {
                a.step(n, &w);
            }
            let s = a.scene(2.0);
            let score = gesture(word, &s).unwrap();
            let len = score.len;
            a.play(12, Rank::Deed, score);
            let mut m = measure::Sizes::default();
            let mut late = vec![];
            for n in 12..12 + (len * PRINTS) as i64 + 12 {
                let b = a.pose;
                let was = [a.told, [a.limb(0).key, a.limb(1).key]];
                let on = [a.limb(0).moving(), a.limb(1).moving()];
                a.step(n, &w);
                let x = measure::measure(&a, Some(&b));
                for s in 0..2 {
                    if a.told[s] != was[0][s] && on[s] {
                        late.push(format!("{:.1}{}", (n - 12) as f32 / PRINTS, ["f", "n"][s]));
                    }
                    for (o, v) in [
                        (&mut m.table, x.table),
                        (&mut m.body, x.body),
                        (&mut m.tip, x.tip),
                        (&mut m.wrist, x.wrist),
                        (&mut m.short, x.short),
                        (&mut m.bend, x.bend),
                        (&mut m.sleeve, x.sleeve),
                        (&mut m.sunk, x.sunk),
                        (&mut m.elbow, x.elbow),
                    ] {
                        o[s] = o[s].max(v[s]);
                    }
                }
                m.hands = m.hands.max(x.hands);
                m.head = m.head.max(x.head);
            }
            let f = |v: [f32; 2]| format!("{:.0}/{:.0}", v[0], v[1]);
            let g = |v: [f32; 2]| format!("{:.1}/{:.1}", v[0], v[1]);
            let two = |v: [f32; 2]| v[0].max(v[1]);
            let bad = two(m.table) > 0.8
                || two(m.body) > 1.0
                || m.hands > 2.3
                || two(m.tip) > 18.0
                || two(m.bend) > 75.0
                || two(m.sleeve) > 1.0
                || two(m.sunk) > 1.0
                || two(m.elbow) > 18.0
                || !late.is_empty();
            if !bad && std::env::var("ALL").is_err() {
                continue;
            }
            println!(
                "{word:12} {sit} {} {} {:.1} | {} {} {} {} {} {} {:.0} {} | {}",
                g(m.table),
                g(m.body),
                m.hands,
                f(m.tip),
                f(m.wrist),
                g(m.short),
                f(m.bend),
                g(m.sleeve),
                g(m.sunk),
                m.head,
                f(m.elbow),
                late.join(" ")
            );
        }
    }
}

/// The practice scene with everything there is to do, or the content files of a folder.
fn script(seed: u64) -> Arc<Script> {
    let files: Vec<(String, String)> = match std::env::var("CONTENT") {
        Ok(dir) => {
            let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
            v.sort();
            v.iter().map(|p| (p.display().to_string(), std::fs::read_to_string(p).unwrap())).collect()
        }
        _ => vec![("practice".into(), everything(include_str!("../../../sim/tests/fixtures/practice.txt"), seed))],
    };
    let list: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let (s, problems) = interp_sim::parse(&list);
    if let Some(p) = problems.first() {
        panic!("{} problems, the first: {p:?}", problems.len());
    }
    Arc::new(s)
}

/// Whole nights in numbers: the worst of everything, and when it was.
fn nights(count: u64) {
    let clock = std::time::Instant::now();
    let mut worst: Vec<(&str, [(f32, u64, f32, i64, Vec<String>); 2])> = vec![];
    let names = ["table", "body", "hands", "tip", "wrist", "short", "bend", "sleeve", "sunk", "head", "elbow"];
    for n in names {
        worst.push((n, std::array::from_fn(|_| (-1.0, 0, 0.0, 0, vec![]))));
    }
    let mut over: Vec<[u32; 2]> = vec![[0; 2]; names.len()];
    let limit = [1.0, 1.4, 2.6, 20.0, 12.5, 0.5, 78.0, 2.0, 2.0, 22.0, 20.0];
    let mut cases = std::collections::BTreeMap::new();
    let (mut prints, mut still) = (0, 0);
    let first: u64 = std::env::var("SEED").ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    for seed in first..first + count {
        let player = players::PLAYERS[seed as usize % 5];
        let mut r = Rehearsal::new(script(seed), player, seed, [0.0, 0.3, 1.0, 3.0][seed as usize / 5 % 4], false);
        let mut before: Option<[Pose; 2]> = None;
        let mut last = i64::MIN;
        while let Some(f) = r.next() {
            if f.print == last {
                continue;
            }
            last = f.print;
            prints += 1;
            still += !f.changed as u32;
            let pose = f.pose;
            let actors = r.acting.actors().unwrap();
            for k in 0..2 {
                let m = measure::measure(actors[k], before.as_ref().map(|b| &b[k]));
                let two = |v: [f32; 2]| v[0].max(v[1]);
                let v = [
                    two(m.table),
                    two(m.body),
                    m.hands,
                    two(m.tip),
                    two(m.wrist),
                    two(m.short),
                    two(m.bend),
                    two(m.sleeve),
                    two(m.sunk),
                    m.head,
                    two(m.elbow),
                ];
                for (i, x) in v.iter().enumerate() {
                    over[i][k] += (*x > limit[i]) as u32;
                    if *x > limit[i] {
                        let deed = actors[k].playing().iter().find(|p| p.contains("Deed")).cloned().unwrap_or_default();
                        let word = deed.split("Deed").next().unwrap_or("").to_string();
                        let e = cases.entry((i, k, word)).or_insert((0u32, 0.0f32, String::new()));
                        e.0 += 1;
                        if *x > e.1 {
                            (e.1, e.2) = (*x, format!("seed {seed} print {last} {deed}"));
                        }
                    }
                    if *x > worst[i].1[k].0 {
                        worst[i].1[k] = (*x, seed, r.time as f32, last, actors[k].playing());
                    }
                }
            }
            before = Some(pose);
        }
    }
    println!("{count} nights, {prints} prints, {still} the same as before, {:.1} s", clock.elapsed().as_secs_f32());
    for (i, (n, w)) in worst.iter().enumerate() {
        println!(
            "{n:7} limit {:5.1}  him {:6.1} over {:4}   her {:6.1} over {:4}",
            limit[i], w[0].0, over[i][0], w[1].0, over[i][1]
        );
    }
    for ((i, k, word), (count, x, at)) in cases {
        println!("{:7} {} {word:12} {count:4} times, worst {x:5.1}: {at}", names[i], ["him", "her"][k]);
    }
}

/// What `Acting::view` takes: print by print, opened anywhere, and after the game was away for a while.
fn cost() {
    let ms = |v: &mut Vec<f32>, what: &str| {
        v.sort_by(f32::total_cmp);
        let at = |k: f32| v[((v.len() - 1) as f32 * k) as usize];
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        println!(
            "{what}: {} calls, mean {mean:.2} ms, middle {:.2}, one in a hundred over {:.2}, worst {:.2}",
            v.len(),
            at(0.5),
            at(0.99),
            at(1.0)
        );
    };
    let (mut prints, mut same, mut opened, mut stalls) = (vec![], vec![], vec![], vec![]);
    for seed in 0..4u64 {
        let (mut night, mut d) = (Night::new(script(seed)), players::Dice::new(seed + 1));
        while night.current.is_some() {
            let c = players::choose(players::PLAYERS[seed as usize % 5], &night, &mut d);
            night.choose(&c).unwrap();
        }
        let mut a = Acting::new(seed);
        let mut ask = |moment: usize, since: f32| {
            let was = a.last().map(|f| f.print);
            let t = std::time::Instant::now();
            a.view(&Now { night: &night, moment, since, speech: None });
            let t = t.elapsed().as_secs_f32() * 1000.0;
            (t, a.last().map(|f| f.print) != was)
        };
        for moment in 0..night.moments.len() {
            // Four times as often as there are prints: most calls get the print that is there.
            for n in 0..96 {
                let (t, new) = ask(moment, n as f32 / 48.0 + 0.01);
                if new { &mut prints } else { &mut same }.push(t);
            }
            if moment % 9 == 5 {
                stalls.push(ask(moment, 60.0).0);
            }
        }
        for k in 0..60 {
            opened.push(ask((k * 37) % night.moments.len(), 0.0).0);
        }
    }
    ms(&mut prints, "a new print");
    ms(&mut same, "the same print again");
    ms(&mut opened, "opened somewhere else");
    ms(&mut stalls, "after a minute away");
}
/// Whether what is on now is what somebody is looking for: a word that is done, an item that is shown, some text, or
/// `doubt`.
fn is(night: &Night, i: usize, w: &str) -> bool {
    match night.moments.get(i).map(|m| &m.what) {
        Some(Event::Did { beat, text, .. }) => night.script().beats[*beat].does == w || w.len() > 6 && text.contains(w),
        Some(Event::Shown { item, .. }) => night.script().items[*item].id == w,
        Some(Event::Said { pieces, .. }) => pieces.iter().any(|p| w.len() > 6 && p.words.contains(w)),
        _ => false,
    }
}
fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let who = if arg.get(2).is_some_and(|a| a == "her") { Who::Inspector } else { Who::Prisoner };
    let k = (who == Who::Inspector) as usize;
    let cell: u32 = std::env::var("CELL").ok().and_then(|c| c.parse().ok()).unwrap_or(236);
    let sit: usize = std::env::var("SIT").ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    if arg[0] == "blind" {
        return blind::moments(&arg[1], arg[2].parse().unwrap());
    }
    if arg[0] == "blindlines" || arg[0] == "blindshown" {
        return blind::lines(&arg[1], who, arg[3].parse().unwrap(), arg[0] == "blindshown");
    }
    if arg[0] == "blindtones" {
        return blind::tones(&arg[1], who, arg[3].parse().unwrap());
    }
    if arg[0] == "cost" {
        return cost();
    }
    if arg[0] == "page" {
        return page(&arg[1], who, arg[3].parse().unwrap(), arg[4].parse().unwrap());
    }
    if arg[0] == "late" {
        return late(arg[2].parse().unwrap());
    }
    if arg[0] == "spoken" {
        return spoken(arg[2].parse().unwrap());
    }
    if arg[0] == "nights" {
        return nights(arg[2].parse().unwrap());
    }
    let num = |v: &str, d: f32| std::env::var(v).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    if arg[0] == "turn" {
        // How somebody looks from behind: `turn OUT.png him|her TWIST:LEAN:YAW:PITCH...`, a picture for each.
        let c = cut([-10.0, 62.0, -14.0, 52.0], cell);
        let mut v = Press::new(c);
        let mut cells = vec![];
        for a in &arg[3..] {
            let n: Vec<f32> = a.split(':').map(|x| x.parse().unwrap()).collect();
            let w = [wish(Who::Prisoner), wish(Who::Inspector)];
            let mut people =
                [0, 1].map(|i| *Actor::new([Who::Prisoner, Who::Inspector][i], 7, 0, &w[i]).step(0, &w[i]));
            let l = Look { twist: n[0], lean: [n[1], 0.0], yaw: n[2], pitch: n[3], neck: [16.0, 0.0], ..w[k].base };
            people[k] = l.pose(who, [0.0; 2], people[k].arm);
            for s in 0..2 {
                // Arms hang in front of the trunk, wherever that is.
                let m = Person::new(who).spec.spine(&people[k]);
                let x = if s == 0 { 1.0 } else { -1.0 };
                let arm = &mut people[k].arm[s];
                arm.wrist = m.transform_point3(vec3(7.0 * x, 6.0, 26.0));
                arm.fingers = m.transform_vector3(vec3(-0.3 * x, 0.0, 1.0));
                arm.back = m.transform_vector3(vec3(x, 0.4, 0.0));
                arm.pole = m.transform_vector3(vec3(x, -0.8, -0.2));
            }
            cells.push(v.draw(&seen(people, &[]), c));
        }
        let (px, w, h) = sheet(&cells, c, num("COLS", 4.0) as u32, 3);
        return interp_gfx::write_png(std::path::Path::new(&arg[1]), w, h, &px).unwrap();
    }
    if arg[0] == "night" {
        // Every STEP-th print of a night, both of them.
        let (from, to): (i64, i64) = (arg[2].parse().unwrap(), arg[3].parse().unwrap());
        let seed = num("SEED", 0.0) as u64;
        let r = std::env::var("CUT").ok().map(|c| {
            let v: Vec<f32> = c.split(',').map(|x| x.parse().unwrap()).collect();
            [v[0], v[1], v[2], v[3]]
        });
        let c = cut(r.unwrap_or(ROOM), cell);
        let mut v = Press::new(c);
        let hurry = num("HURRY", [0.0, 0.3, 1.0, 3.0][seed as usize / 5 % 4]);
        let voiced = std::env::var("VOICE").is_ok();
        let mut r = Rehearsal::new(script(seed), players::PLAYERS[seed as usize % 5], seed, hurry, voiced);
        let mut cells = vec![];
        let (mut last, step) = (i64::MIN, num("STEP", 6.0) as i64);
        // Not from the beginning but from where this word is done, this thing shown, or this feeling had.
        let (mut from, mut to) = (from, to);
        let mut waits = std::env::var("AT").ok();
        loop {
            if r.next().is_none() {
                break;
            }
            let f = r.acting.last().unwrap();
            if let Some(w) = &waits {
                let nth = num("NTH", -1.0);
                let doubt = w == "doubt" && r.acting.doubting().contains(&true);
                let on = doubt || is(&r.night, r.moment, w) && (nth < 0.0 || nth as usize == r.moment);
                if !on {
                    continue;
                }
                println!("print {} is where {w} begins", f.print);
                (from, to) = (f.print + from, f.print + to);
                waits = None;
            }
            if f.print == last || f.print < from || (f.print - from) % step != 0 {
                continue;
            }
            if f.print >= to {
                break;
            }
            last = f.print;
            if std::env::var("OPEN").is_ok() {
                // The first turn of the player from here on, as somebody sees it who opens a saved night there.
                if r.moment < r.night.moments.len() {
                    continue;
                }
                let mut late = Acting::new(seed);
                for since in [0.0, 0.1, 0.5, 1.0, 2.0, 4.0, 8.0, 12.0, 30.0, 60.0, 61.0, 600.0] {
                    late.view(&Now { night: &r.night, moment: r.moment, since, speech: None });
                    cells.push(v.draw(&view::view(late.last().unwrap()), c));
                }
                break;
            }
            let seen = view::view(f);
            cells.push(v.draw(&seen, c));
            if std::env::var("SAY").is_ok() {
                let a = r.acting.actors().unwrap();
                let what = r.night.moments.get(r.moment).map(|m| match &m.what {
                    Event::Said { by, to, pieces, .. } => {
                        let words = pieces.iter().map(|p| format!("[{:?}] {}", p.tone, p.words));
                        format!("{by:?} speaks to {to:?}: {}", words.collect::<Vec<_>>().join(" "))
                    }
                    Event::Told { to, .. } => format!("you, to {to:?}"),
                    Event::Voice { .. } => "you".into(),
                    Event::Did { beat, who, text } => {
                        format!("{who:?} {}: {text}", r.night.script().beats[*beat].does)
                    }
                    Event::Shown { .. } => "shown".into(),
                    Event::Tape(_) => "tape".into(),
                    Event::Silence { .. } => "silence".into(),
                });
                println!(
                    "{:3} print {last}: {} | {:?} | {:?}",
                    cells.len(),
                    what.unwrap_or("your turn".into()),
                    a[0].playing(),
                    a[1].playing()
                );
            }
        }
        let (px, w, h) = sheet(&cells, c, num("COLS", 8.0) as u32, 3);
        interp_gfx::write_png(std::path::Path::new(&arg[1]), w, h, &px).unwrap();
        return println!("{} pictures", cells.len());
    }
    if arg[0] == "find" {
        // In which nights a word is done, and when.
        for seed in 0..num("SEEDS", 40.0) as u64 {
            let (mut night, mut d) = (Night::new(script(seed)), players::Dice::new(seed + 1));
            while night.current.is_some() {
                let c = players::choose(players::PLAYERS[seed as usize % 5], &night, &mut d);
                night.choose(&c).unwrap();
            }
            for w in &arg[2..] {
                let at: Vec<usize> = (0..night.moments.len()).filter(|i| is(&night, *i, w)).collect();
                if !at.is_empty() {
                    println!("{w:12} night {seed}: moments {at:?}");
                }
            }
        }
        return;
    }
    if arg[0] == "free" {
        // How much room there is between resting arms, for something standing on the table: centimetres.
        use interp_stage::rig::{Stick, hand_sticks};
        let mut all: Vec<(usize, usize, Stick)> = vec![];
        for (k, who) in [Who::Prisoner, Who::Inspector].into_iter().enumerate() {
            for sit in 0..7 {
                let mut a = Actor::new(who, 7, sit, &wish(who));
                a.step(0, &wish(who));
                for s in 0..2 {
                    let j = a.p.spec.arm(&a.pose, s);
                    let m = a.p.spec.hand_mat(&a.pose, s);
                    let mut v: Vec<Stick> =
                        hand_sticks(&a.p.spec.hand, &a.pose.arm[s].pose).iter().map(|x| x.moved(&m)).collect();
                    v.push(Stick { a: j[1], b: j[2], ra: 5.5, rb: 4.0 });
                    all.extend(v.into_iter().map(|x| (k, sit, x.moved(&a.p.spec.root))));
                }
            }
        }
        for z in (-14..=28).step_by(3) {
            let row = (-20..=22).step_by(3).map(|x| {
                let mut near = [(99.0f32, 0); 2];
                for (k, sit, s) in &all {
                    for y in [1.0, 4.0] {
                        let d = s.to(vec3(x as f32, y, z as f32));
                        if d < near[*k].0 {
                            near[*k] = (d, *sit);
                        }
                    }
                }
                let n = if near[0].0 < near[1].0 { ("h", near[0]) } else { ("i", near[1]) };
                format!("{:5.0}{}{}", n.1.0, n.0, n.1.1)
            });
            println!("z {z:3} {}", row.collect::<Vec<_>>().join(" "));
        }
        return println!("  x   {}", (-20..=22).step_by(3).map(|x| format!("{x:7}")).collect::<Vec<_>>().join(" "));
    }
    if arg[0] == "table" {
        // The table with these on it, each `Name,x,z,turn,height`.
        let c = cut([-26.0, 38.0, -12.0, 24.0], cell);
        let rest = [Who::Prisoner, Who::Inspector].map(|who| {
            let mut a = Actor::new(who, 7, sit, &wish(who));
            a.step(0, &wish(who));
            a.pose
        });
        let mut v = seen(rest, &[]);
        for a in &arg[2..] {
            let q: Vec<&str> = a.split(',').collect();
            let t = interp_stage::Thing::ALL.into_iter().find(|t| format!("{t:?}") == q[0]).unwrap();
            let n: Vec<f32> = q[1..].iter().map(|x| x.parse().unwrap()).collect();
            let up = Mat4::from_translation(vec3(0.0, n.get(3).copied().unwrap_or(0.0), 0.0));
            v.room.put_at(
                t,
                if n.is_empty() { t.place().at } else { up * interp_stage::Place::flat(n[0], n[1], n[2]).at },
            );
        }
        let px = Press::new(c).draw(&v, c);
        return interp_gfx::write_png(std::path::Path::new(&arg[1]), c.w, c.h, &px).unwrap();
    }
    if arg[0] == "moods" {
        // Each of the six for both of them, and what the simulation can make of them on top.
        let c = cut(ROOM, cell);
        let mut v = Press::new(c);
        let mut cells = vec![];
        for (i, m) in MOODS.iter().enumerate() {
            let sit = [[2, 5], [1, 1], [0, 0], [4, 4], [5, 5], [6, 6]][i];
            let full = num("SHARE", 0.72);
            let poses: [Pose; 2] = std::array::from_fn(|k| {
                let who = [Who::Prisoner, Who::Inspector][k];
                let calm = mood(who, Mood::Patience);
                let w = Wish { base: calm.mix(&mood(who, *m), full), ..wish(who) };
                let mut a = Actor::new(who, 7, sit[k], &w);
                for n in 0..30 {
                    a.step(n, &w);
                }
                a.pose
            });
            cells.push(v.draw(&seen(poses, &[]), c));
        }
        let (px, w, h) = sheet(&cells, c, num("COLS", 3.0) as u32, 3);
        interp_gfx::write_png(std::path::Path::new(&arg[1]), w, h, &px).unwrap();
        return;
    }
    if arg[0] == "numbers" {
        let words: Vec<String> =
            if arg.len() > 3 { arg[3..].to_vec() } else { GESTURES.iter().map(|w| w.to_string()).collect() };
        let all = std::env::var("SIT").is_err();
        return numbers(who, &words, if all && arg.len() > 3 { 0..7 } else { sit..sit + 1 });
    }
    let view = std::env::var("CUT").ok().map(|c| {
        let v: Vec<f32> = c.split(',').map(|x| x.parse().unwrap()).collect();
        [v[0], v[1], v[2], v[3]]
    });
    let near = if who == Who::Prisoner { [-64.0, 2.0, -10.0, 50.0] } else { [-2.0, 64.0, -10.0, 50.0] };
    let c = cut(view.unwrap_or(near), cell);
    let mut v = Press::new(c);
    let mut cells = vec![];
    let mut cols = 8;
    // The other one sits there.
    let rest = [Who::Prisoner, Who::Inspector].map(|who| {
        let w = wish(who);
        let mut a = Actor::new(who, 7, 0, &w);
        a.step(0, &w);
        a.pose
    });
    let mut one = |p: &(Pose, Vec<Thing>)| {
        let mut poses = rest;
        poses[k] = p.0;
        cells.push(v.draw(&seen(poses, &p.1), c));
    };
    match arg[0].as_str() {
        "sits" => {
            cols = 4;
            for sit in 0..7 {
                let w = wish(who);
                let mut a = Actor::new(who, 7, sit, &w);
                for n in 0..14 {
                    a.step(n, &w);
                }
                one(&(a.pose, a.things()));
            }
        }
        "tones" => {
            for tone in TONES {
                if arg.len() > 3 && !arg[3..].contains(&format!("{tone:?}").to_lowercase()) {
                    continue;
                }
                for p in said(who, tone, sit, num("SEED", 3.0) as u64, num("KEYS", 8.0) as i64, num("CLOSE", 0.1)) {
                    cells.push(v.draw(&p, c));
                }
            }
        }
        "gestures" => {
            for word in &arg[3..] {
                let (len, all) = run(who, word, sit);
                let keys = num("KEYS", 8.0) as usize;
                for i in 0..keys {
                    let t = len * (i as f32 + 0.5) / keys as f32;
                    one(&all[((t * PRINTS) as usize).min(all.len() - 1)]);
                }
            }
        }
        "prints" => {
            let (_, all) = run(who, &arg[3], sit);
            let (a, b): (f32, f32) = (arg[4].parse().unwrap(), arg[5].parse().unwrap());
            cols = std::env::var("COLS").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
            for p in &all[(a * PRINTS) as usize..((b * PRINTS) as usize).min(all.len())] {
                one(p);
            }
        }
        x => panic!("{x}?"),
    }
    if let Ok(c) = std::env::var("COLS") {
        cols = c.parse().unwrap();
    }
    let (px, w, h) = sheet(&cells, c, cols, 3);
    interp_gfx::write_png(std::path::Path::new(&arg[1]), w, h, &px).unwrap();
    println!("{} pictures", cells.len());
}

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
/// The same words, said in this tone: some prints out of the whole line, evenly.
fn said(who: Who, tone: Tone, sit: usize, seed: u64, keys: i64, close: f32) -> Vec<interp_stage::View> {
    let live = Live {
        words: "It rained all morning, and the bread was late again. I waited, like everybody else.".into(),
        means: vec![],
        tone,
        shows: vec![],
        feels: vec![],
        yes: None,
        names: vec![],
        beats: 66,
        honest: true,
        flags: vec![],
        settles: vec![],
    };
    // The other one sits there and listens.
    let mut people = [Who::Prisoner, Who::Inspector].map(|who| {
        let w = wish(who);
        let mut a = Actor::new(who, 7, 0, &w);
        a.step(0, &w);
        a.pose
    });
    let w = Wish { gaze: talk::facing(tone), ..wish(who) };
    let mut a = Actor::new(who, 7, sit, &w);
    for n in 0..12 {
        a.step(n, &w);
    }
    let plan = talk::plan(&[&live], None, |_| false);
    let mut d = interp_acting::dice::Dice::new(seed);
    a.play(12, Rank::Talk, talk::talk(who, &[&live], &plan, &a.sits[sit], close, &mut d));
    let (n, mut was, mut all) = ((plan.seconds * PRINTS) as i64, 0.0, vec![]);
    for i in 0..n {
        let m = talk::mouth(None, &plan, i as f32 / PRINTS, 1.0 / PRINTS, was);
        was = m.map(|m| m.open).unwrap_or(0.0);
        a.step(12 + i, &Wish { mouth: m, ..w });
        if (i * keys) / n != ((i + 1) * keys) / n {
            people[(who == Who::Inspector) as usize] = a.pose;
            all.push(seen(people, &a.things()));
        }
    }
    all
}

/// Whether what the page says somebody does is done while it says so: `late - NIGHTS`. HURRY=clicks in a second.
fn late(nights: u64) {
    let hurry = std::env::var("HURRY").ok().and_then(|h| h.parse().ok()).unwrap_or(0.0);
    let (mut all, mut never, mut slow, mut on) = (0, std::collections::BTreeMap::new(), vec![], 0.0f32);
    let mut sum = 0.0f32;
    for seed in 0..nights {
        let mut r = Rehearsal::new(script(seed), players::PLAYERS[seed as usize % 5], seed, hurry, true);
        // What is on, since when, and when it was first seen to be done.
        let mut now: Option<(usize, String, Who, f64, Option<f64>)> = None;
        loop {
            let Some(_) = r.next() else { break };
            let (moment, time) = (r.moment, r.time);
            if now.as_ref().is_none_or(|n| n.0 != moment) {
                if let Some((_, word, who, since, seen)) = now.take()
                    && !word.is_empty()
                {
                    all += 1;
                    on += (time - since) as f32;
                    match seen {
                        None => *never.entry(format!("{who:?} {word}")).or_insert(0) += 1,
                        Some(t) => {
                            sum += (t - since) as f32;
                            if t - since > 0.6 {
                                slow.push(format!(
                                    "{:.1} of {:.1} s: {who:?} {word}, night {seed}",
                                    t - since,
                                    time - since
                                ));
                            }
                        }
                    }
                }
                let what = r.night.moments.get(moment).map(|m| &m.what);
                let word = what.and_then(|w| interp_acting::night::deed(&r.night, w));
                let (who, word) = word.map(|w| (w.0, w.1.to_string())).unwrap_or((Who::Prisoner, String::new()));
                now = Some((moment, word, who, time, None));
            }
            let (_, word, who, _, seen) = now.as_mut().unwrap();
            let k = (*who == Who::Inspector) as usize;
            let a = r.acting.actors().unwrap()[k];
            let turned = ["goes", "back", "hurries", "rises", "lifts"].iter().any(|w| a.doing(w));
            if seen.is_none() && !word.is_empty() && (turned || a.plays(word)) {
                *seen = Some(time);
            }
        }
    }
    println!("{all} things done, {:.1} s each on the page, begun after {:.2} s", on / all as f32, sum / all as f32);
    println!("{} begun later than 0.6 s:\n{}", slow.len(), slow[..slow.len().min(30)].join("\n"));
    println!("never begun while it says so: {never:?}");
}

/// Whether it can be seen that somebody speaks, second by second of every line: `spoken - NIGHTS`. A second is silent
/// when the mouth never opens properly and neither the head nor a hand goes anywhere.
fn spoken(nights: u64) {
    for who in [Who::Prisoner, Who::Inspector] {
        let k = (who == Who::Inspector) as usize;
        let (mut all, mut silent, mut down, mut busy) = (0, 0, 0, 0);
        let (mut jaw, mut head, mut hand) = (0.0, 0.0, 0.0);
        let mut worst = vec![];
        for seed in 0..nights {
            let mut r = Rehearsal::new(script(seed), players::PLAYERS[seed as usize % 5], seed, 0.0, true);
            let mut second: Vec<(f32, Vec3, [Vec3; 2], f32, bool)> = vec![];
            let mut last = i64::MIN;
            let mut on = usize::MAX;
            while r.next().is_some() {
                let f = r.acting.last().unwrap();
                if f.print == last {
                    continue;
                }
                last = f.print;
                let said = matches!(r.night.moments.get(r.moment).map(|m| &m.what), Some(Event::Said { by, .. }) if *by == who);
                if !said || on != r.moment {
                    second.clear();
                    on = r.moment;
                }
                if !said {
                    continue;
                }
                let a = r.acting.actors().unwrap()[k];
                let tip = |s: usize| a.hand_mat(s).transform_point3(vec3(0.0, 0.0, 12.0));
                let mouth = a.skull().transform_point3(vec3(0.0, -8.0, 9.0));
                let deed = a.playing().iter().any(|p| p.contains("Deed") && !p.contains("gone"));
                second.push((a.pose.jaw, mouth, [tip(0), tip(1)], a.pose.pitch, deed));
                if second.len() < 12 {
                    continue;
                }
                let way = |f: &dyn Fn(usize) -> Vec3| (1..12).map(|i| f(i).distance(f(i - 1))).sum::<f32>();
                let open = second.iter().filter(|s| s.0 >= 0.3).count();
                let h = way(&|i| second[i].1);
                let t = way(&|i| second[i].2[0]).max(way(&|i| second[i].2[1]));
                all += 1;
                jaw += open as f32;
                head += h;
                hand += t;
                down += (second.iter().filter(|s| s.3 > 17.0).count() > 6) as u32;
                let still = open < 2 && h < 5.0 && t < 6.0;
                busy += (still && second[6].4) as u32;
                if still {
                    silent += 1;
                    worst.push(format!("night {seed} print {last}"));
                }
                second.clear();
            }
        }
        let n = all.max(1) as f32;
        println!(
            "{who:?}: {all} seconds of speech, silent {silent} ({busy} of them with something from before), head down {down}, \
             open in {:.1} of 12 prints, head {:.1} cm, hand {:.1} cm a second",
            jaw / n,
            head / n,
            hand / n
        );
        println!("  {}", worst.iter().take(12).cloned().collect::<Vec<_>>().join(", "));
    }
}

/// Every sentence of the page in a night where it is on: `page OUT.png him|her FROM TO`, the FROMth to the TOth of
/// the content files, two pictures each, WHEN=seconds,seconds after it has come. FIND=nights to look for it in.
fn page(out: &str, who: Who, from: usize, to: usize) {
    let s = script(0);
    let texts: Vec<_> = s.beats.iter().filter(|b| b.who == who && !b.does.is_empty()).collect();
    let texts: Vec<_> = texts.iter().flat_map(|b| b.texts.iter().map(|t| (b.does.clone(), t.clone()))).collect();
    // Only these, by a few of their words.
    let only = std::env::var("ONLY").unwrap_or_default();
    let texts: Vec<_> =
        texts.into_iter().filter(|t| only.is_empty() || only.split('|').any(|o| t.1.contains(o))).collect();
    let wanted = &texts[from.min(texts.len())..to.min(texts.len())];
    let mut found: Vec<Option<(Arc<Night>, usize)>> = vec![None; wanted.len()];
    let env = |v: &str, d: &str| std::env::var(v).unwrap_or(d.into());
    for seed in 0..env("FIND", "160").parse().unwrap() {
        if found.iter().all(Option::is_some) {
            break;
        }
        let (mut night, mut d) = (Night::new(s.clone()), players::Dice::new(seed + 1));
        while night.current.is_some() {
            let c = players::choose(players::PLAYERS[seed as usize % 5], &night, &mut d);
            night.choose(&c).unwrap();
        }
        let night = Arc::new(night);
        for (i, m) in night.moments.iter().enumerate() {
            let Event::Did { text, .. } = &m.what else { continue };
            for (n, w) in wanted.iter().enumerate() {
                if found[n].is_none() && w.1 == *text {
                    found[n] = Some((night.clone(), i));
                }
            }
        }
    }
    let cell: u32 = env("CELL", "250").parse().unwrap();
    let c = cut([-62.0, 62.0, -12.0, 52.0], cell);
    let mut v = Press::new(c);
    let mut cells = vec![];
    let when: Vec<f32> = env("WHEN", "0.95,2.0").split(',').map(|t| t.parse().unwrap()).collect();
    for (n, f) in found.iter().enumerate() {
        println!("{:3} {:12} {}{}", from + n, wanted[n].0, if f.is_none() { "(not found) " } else { "" }, wanted[n].1);
        let Some((night, i)) = f else { continue };
        let mut a = Acting::new(3);
        for m in i.saturating_sub(3)..*i {
            for t in 0..18 {
                a.view(&Now { night, moment: m, since: t as f32 / 12.0, speech: None });
            }
        }
        let mut t = 0.0;
        for w in &when {
            while t < *w {
                a.view(&Now { night, moment: *i, since: t, speech: None });
                t += 1.0 / 12.0;
            }
            cells.push(v.draw(&view::view(a.last().unwrap()), c));
        }
    }
    let (px, w, h) = sheet(&cells, c, env("COLS", "8").parse().unwrap(), 3);
    interp_gfx::write_png(std::path::Path::new(out), w, h, &px).unwrap();
    println!("{} pictures", cells.len());
}
