//! Moments of nights in a shuffled order, for somebody who has to say what they see. The key goes to a file.
use super::*;
use std::fmt::Write;

struct Film {
    seed: u64,
    prints: Vec<(i64, usize, bool, [bool; 2], interp_stage::View)>,
    what: Vec<(String, String)>,
}
fn film(seed: u64) -> Film {
    let mut r = Rehearsal::new(script(seed), players::PLAYERS[seed as usize % 5], seed, 0.0, true);
    let mut f = Film { seed, prints: vec![], what: vec![] };
    loop {
        if r.next().is_none() || f.prints.len() > 5200 {
            break;
        }
        let x = r.acting.last().unwrap();
        if f.prints.last().is_some_and(|p| p.0 == x.print) {
            continue;
        }
        let wait = r.moment >= r.night.moments.len();
        f.prints.push((x.print, r.moment, wait, r.acting.doubting(), view::view(x)));
    }
    for (i, m) in r.night.moments.iter().enumerate() {
        let top = [Who::Prisoner, Who::Inspector]
            .map(|w| format!("{:?}", interp_acting::rest::heart(r.night.mind(w), w, i as u32 + 1).top()));
        let live = |p: &[Live]| {
            p.iter().map(|p| format!("{:?}{:?}{:?}", p.tone, p.shows, p.feels)).collect::<Vec<_>>().join(" ")
        };
        let (kind, more) = match &m.what {
            Event::Said { by, to, pieces, .. } => (format!("{by:?} speaks"), format!("to {to:?} {}", live(pieces))),
            Event::Told { to, pieces, .. } => (format!("you to {to:?}"), live(pieces)),
            Event::Voice { to, words, .. } => (format!("you to {to:?}"), format!("answer {:?}", words.tone)),
            Event::Did { beat, who, .. } => {
                ("did".to_string(), format!("{who:?} {}", r.night.script().beats[*beat].does))
            }
            Event::Shown { by, .. } => ("shown".to_string(), format!("{by:?}")),
            Event::Tape(on) => ("tape".to_string(), format!("{on}")),
            Event::Silence { who } => ("silence".to_string(), format!("{who:?}")),
        };
        f.what.push((kind, format!("{more} | mood him {} her {}", top[0], top[1])));
    }
    f
}

pub fn moments(dir: &str, seed: u64) {
    let num = |v: &str, d: f32| std::env::var(v).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let mut d = interp_acting::dice::Dice::new(seed);
    let mut below = |n: usize| d.below(n);
    let films: Vec<Film> = (0..5).map(|k| film(seed % 1000 + k)).collect();
    // film, first print, step, category
    let mut all: Vec<(usize, usize, usize, String)> = vec![];
    let mut take = |cat: &str, n: usize, step: usize, found: Vec<(usize, usize)>, all: &mut Vec<_>| {
        let mut found = found;
        for _ in 0..n {
            if found.is_empty() {
                break;
            }
            let (f, p) = found.swap_remove(below(found.len()));
            all.push((f, p, step, cat.to_string()));
        }
    };
    let begins = |kind: &str, len: usize| -> Vec<(usize, usize)> {
        let mut v = vec![];
        for (k, f) in films.iter().enumerate() {
            for i in 1..f.prints.len().saturating_sub(40) {
                let (a, b) = (&f.prints[i - 1], &f.prints[i]);
                let same = a.1 == b.1 && a.2 == b.2;
                let on = match kind {
                    "wait" => b.2,
                    "doubt him" => b.3[0] && !a.3[0],
                    "doubt her" => b.3[1] && !a.3[1],
                    x => !b.2 && f.what[b.1].0 == x,
                };
                let on = on && (kind.starts_with("doubt") || !same);
                let lasts = f.prints[i..].iter().take_while(|p| p.1 == b.1 && p.2 == b.2).count();
                if on && (kind.starts_with("doubt") || lasts >= len) {
                    v.push((k, i));
                }
            }
        }
        v
    };
    for (cat, n) in [("Prisoner speaks", 6), ("Inspector speaks", 6), ("you to Prisoner", 5), ("you to Inspector", 5)] {
        take(cat, n, 7, begins(cat, 26), &mut all);
    }
    for (cat, n) in [("doubt him", 3), ("doubt her", 3)] {
        take(cat, n, 5, begins(cat, 0), &mut all);
    }
    for (cat, n) in [("wait", 3), ("shown", 2), ("did", 5)] {
        take(cat, n, 7, begins(cat, 10), &mut all);
    }
    for i in (1..all.len()).rev() {
        let j = below(i + 1);
        all.swap(i, j);
    }
    let c = cut(ROOM, num("CELL", 470.0) as u32);
    let mut press = Press::new(c);
    let mut key = String::new();
    for (n, group) in all.chunks(5).enumerate() {
        let mut cells = vec![];
        for (row, (f, p, step, cat)) in group.iter().enumerate() {
            let film = &films[*f];
            for i in 0..4 {
                let at = (p + 3 + i * step).min(film.prints.len() - 1);
                cells.push(press.draw(&film.prints[at].4, c));
            }
            let m = &film.prints[*p];
            let w = film.what.get(m.1).cloned().unwrap_or_default();
            writeln!(
                key,
                "sheet {n} row {}: {cat} | {} | {} | seed {} moment {} print {} step {step}",
                row + 1,
                w.0,
                w.1,
                film.seed,
                m.1,
                m.0
            )
            .unwrap();
        }
        let (px, w, h) = sheet(&cells, c, 4, 3);
        interp_gfx::write_png(std::path::Path::new(&format!("{dir}/m{n:02}.png")), w, h, &px).unwrap();
    }
    std::fs::write(format!("{dir}/key_moments.txt"), key).unwrap();
    println!("{} moments", all.len());
}
