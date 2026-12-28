//! Looks at the acting: strips of prints side by side.
//!
//! `view gestures OUT.png him|her WORD...`  eight keys of each gesture in a row
//! `view prints OUT.png him|her WORD FROM TO`  every print between two moments of a gesture
//! Set `LINO_MESH=1.8` for quicker sculpting, `CELL` for the width of a cell and `CUT=l,r,b,t` for another view.

mod draw;

use draw::*;
use glam::*;
use interp_acting::actor::*;
use interp_acting::gestures::gesture;
use interp_acting::look::*;
use interp_acting::measure;
use interp_acting::room;
use interp_acting::score::*;
use interp_acting::things::Thing;
use interp_sim::Who;
use interp_stage::chr::Pose;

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

/// One gesture from rest to rest: every print of it.
fn run(who: Who, word: &str, sit: usize) -> (f32, Vec<(Pose, Vec<Thing>)>) {
    let w = wish(who);
    let mut a = Actor::new(who, 7, sit, &w);
    for n in 0..12 {
        a.step(n, &w);
    }
    let s = a.scene(2.0, 0);
    let score = gesture(word, &s).unwrap_or_else(|| panic!("no gesture {word}"));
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
            let s = a.scene(2.0, 0);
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

pub const WORDS: &[&str] = &[
    "note",
    "reread",
    "folder",
    "slide",
    "fold",
    "pencil_down",
    "tap",
    "count",
    "glance",
    "stare",
    "watch_mouth",
    "look_across",
    "look_down",
    "look_window",
    "look_tape",
    "look_paper",
    "lean_in",
    "lean_back",
    "sit_up",
    "shift",
    "freeze",
    "shrug",
    "nod",
    "shake_head",
    "wince",
    "whisper",
    "hide_hands",
    "open_hands",
    "point",
    "rub_knee",
    "touch_chin",
    "rub_eyes",
    "cover_face",
    "glasses",
    "warm_hands",
    "push_away",
    "drink",
    "eat",
    "kettle",
    "pour",
    "tape",
    "smile",
    "laugh",
    "weep",
    "anger",
    "sigh",
];

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let who = if arg.get(2).is_some_and(|a| a == "her") { Who::Inspector } else { Who::Prisoner };
    let k = (who == Who::Inspector) as usize;
    let cell: u32 = std::env::var("CELL").ok().and_then(|c| c.parse().ok()).unwrap_or(236);
    let sit: usize = std::env::var("SIT").ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    if arg[0] == "numbers" {
        let words: Vec<String> =
            if arg.len() > 3 { arg[3..].to_vec() } else { WORDS.iter().map(|w| w.to_string()).collect() };
        let all = std::env::var("SIT").is_err();
        return numbers(who, &words, if all && arg.len() > 3 { 0..7 } else { sit..sit + 1 });
    }
    let view = std::env::var("CUT").ok().map(|c| {
        let v: Vec<f32> = c.split(',').map(|x| x.parse().unwrap()).collect();
        [v[0], v[1], v[2], v[3]]
    });
    let near = if who == Who::Prisoner { [-64.0, 2.0, -10.0, 50.0] } else { [-2.0, 64.0, -10.0, 50.0] };
    let c = cut(view.unwrap_or(near), cell);
    let v = View::new();
    let mut cells = vec![];
    let mut cols = 8;
    let mut one = |p: &(Pose, Vec<Thing>)| {
        let mut poses = [None, None];
        poses[k] = Some(&p.0);
        cells.push(v.draw(poses, &p.1, 1427.0, 0.4, c));
    };
    match arg[0].as_str() {
        "gestures" => {
            for word in &arg[3..] {
                let (len, all) = run(who, word, sit);
                for i in 0..8 {
                    let t = len * (i as f32 + 0.5) / 8.0;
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
    let (px, w, h) = sheet(&cells, c, cols, 3);
    interp_gfx::write_png(std::path::Path::new(&arg[1]), w, h, &px).unwrap();
    println!("{} pictures", cells.len());
}
