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
            let mut doubts = [false; 2];
            for i in 0..4 {
                let at = (p + 3 + i * step).min(film.prints.len() - 1);
                (0..2).for_each(|k| doubts[k] |= film.prints[at].3[k]);
                cells.push(press.draw(&film.prints[at].4, c));
            }
            let m = &film.prints[*p];
            let w = film.what.get(m.1).cloned().unwrap_or_default();
            writeln!(
                key,
                "sheet {n} row {}: {cat} | {} | {} | seed {} moment {} print {} step {step} | doubting him {} her {}",
                row + 1,
                w.0,
                w.1,
                film.seed,
                m.1,
                m.0,
                doubts[0],
                doubts[1]
            )
            .unwrap();
        }
        let (px, w, h) = sheet(&cells, c, 4, 3);
        interp_gfx::write_png(std::path::Path::new(&format!("{dir}/m{n:02}.png")), w, h, &px).unwrap();
    }
    std::fs::write(format!("{dir}/key_moments.txt"), key).unwrap();
    println!("{} moments", all.len());
}

/// The same words in every tone, for one of them, in a shuffled order: `t0.png`, `t1.png` and `key_tones.txt`.
pub fn tones(dir: &str, who: Who, seed: u64) {
    let num = |v: &str, d: f32| std::env::var(v).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let mut d = interp_acting::dice::Dice::new(seed);
    let mut order: Vec<Tone> = TONES.to_vec();
    for i in (1..order.len()).rev() {
        order.swap(i, d.below(i + 1));
    }
    let near = if who == Who::Prisoner { [-64.0, 2.0, -10.0, 50.0] } else { [-2.0, 64.0, -10.0, 50.0] };
    let c = cut(near, num("CELL", 300.0) as u32);
    let mut press = Press::new(c);
    let mut key = String::new();
    for (n, group) in order.chunks(5).enumerate() {
        let mut cells = vec![];
        for (row, tone) in group.iter().enumerate() {
            let sit = [0, 1, 3][d.below(3)];
            for v in said(who, *tone, sit, d.next() as u64, 6, num("CLOSE", 0.1)) {
                cells.push(press.draw(&v, c));
            }
            writeln!(key, "t{n} row {}: {tone:?}, seat {sit}", row + 1).unwrap();
        }
        let (px, w, h) = sheet(&cells, c, 6, 3);
        interp_gfx::write_png(std::path::Path::new(&format!("{dir}/t{n}.png")), w, h, &px).unwrap();
    }
    std::fs::write(format!("{dir}/key_tones.txt"), key).unwrap();
}

/// Pieces of lines as they come in nights, one for every tone that is there, shuffled: `l0.png` ... and `key_lines.txt`.
/// Or, with `shown`, one for everything that is marked inside of a line: weeping, pointing, and so on.
pub fn lines(dir: &str, who: Who, seed: u64, shown: bool) {
    use interp_acting::rehearse::hear;
    use interp_acting::talk;
    let num = |v: &str, d: f32| std::env::var(v).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let mut d = interp_acting::dice::Dice::new(seed);
    // Tone, what is said, and the prints of the piece.
    let mut all: Vec<(String, String, Vec<interp_stage::View>)> = vec![];
    let across = num("ACROSS", 5.0) as usize;
    for s in seed % 1000..seed % 1000 + num("NIGHTS", 6.0) as u64 {
        let mut r = Rehearsal::new(script(s), players::PLAYERS[s as usize % 5], s, 0.0, true);
        let (mut last, mut on) = (i64::MIN, usize::MAX);
        let (mut first, mut plan) = (0, talk::Plan::default());
        while r.next().is_some() {
            let print = r.acting.last().unwrap().print;
            let Some(Event::Said { by, pieces, .. }) = r.night.moments.get(r.moment).map(|m| &m.what) else { continue };
            if *by != who || print == last {
                continue;
            }
            last = print;
            if on != r.moment {
                (on, first) = (r.moment, print);
                let h = hear(&r.night, on).unwrap();
                let speech = interp_acting::Speech { seconds: h.seconds, mouth: &h.mouth, words: &h.words };
                plan = talk::plan(&pieces.iter().collect::<Vec<_>>(), Some(&speech), |_| false);
            }
            let t = (print - first) as f32 / PRINTS;
            let Some(n) = plan.pieces.iter().position(|p| t >= p.0 && t < p.1) else { continue };
            let kind = match pieces[n].shows.first() {
                Some(s) if shown => format!("{s:?}"),
                None if shown => continue,
                _ if plan.pieces[n].1 - plan.pieces[n].0 < 1.3 => continue,
                _ => format!("{:?}", pieces[n].tone),
            };
            let id = format!("night {s} moment {on} piece {n}: {}", pieces[n].words);
            if all.last().is_none_or(|l| l.1 != id) {
                all.push((kind, id, vec![]));
            }
            all.last_mut().unwrap().2.push(view::view(r.acting.last().unwrap()));
        }
    }
    let mut rows = vec![];
    let mut kinds: Vec<String> = all.iter().map(|a| a.0.clone()).collect();
    kinds.sort();
    kinds.dedup();
    for tone in kinds {
        for _ in 0..num("EACH", 1.0) as usize {
            let of: Vec<usize> = (0..all.len()).filter(|i| all[*i].0 == tone && !all[*i].2.is_empty()).collect();
            if !of.is_empty() {
                let n = of[d.below(of.len())];
                rows.push((tone.clone(), all[n].1.clone(), std::mem::take(&mut all[n].2)));
            }
        }
    }
    for i in (1..rows.len()).rev() {
        rows.swap(i, d.below(i + 1));
    }
    let c = cut(ROOM, num("CELL", 370.0) as u32);
    let mut press = Press::new(c);
    let mut key = String::new();
    for (n, group) in rows.chunks(5).enumerate() {
        let mut cells = vec![];
        for (row, (tone, id, prints)) in group.iter().enumerate() {
            for i in 0..across {
                cells.push(press.draw(&prints[(prints.len() * (2 * i + 1) / 2 / across).min(prints.len() - 1)], c));
            }
            writeln!(key, "l{n} row {}: {tone} | {id}", row + 1).unwrap();
        }
        let (px, w, h) = sheet(&cells, c, across as u32, 3);
        interp_gfx::write_png(std::path::Path::new(&format!("{dir}/l{n}.png")), w, h, &px).unwrap();
    }
    std::fs::write(format!("{dir}/key_lines.txt"), key).unwrap();
}
