//! Finding out whether a page holds: the hardest writing that is allowed, and a look at everything
//! that was drawn for text that is cut off, covered or on top of other text.

use interp_gfx::*;
use interp_sim::*;
use std::sync::Arc;

/// The same script with one paper of every make added at the end, so that all of them can be looked at,
/// and something on the first page if there was nothing.
pub fn with_papers(s: &Script) -> Arc<Script> {
    let mut s = s.clone();
    let first = s.items.iter().find(|i| i.how != How::Memory).cloned();
    for (title, from, how, words) in [
        ("a receipt", "the market hall", None, ["Two lamps, one of them cracked.", "Paid in coins."].as_slice()),
        ("a note", "", None, &["The key is where it always is. Do not wait for me."]),
        ("a photograph", "taken from a window", Some(How::Picture), &["Three people beside a wall."]),
        ("a letter", "the waterworks", None, &["The pipes will be closed on Friday.", "We regret nothing."]),
    ] {
        let Some(mut i) = first.clone() else { break };
        (i.id, i.title, i.from) = (title.replace(' ', "_"), title.into(), from.into());
        i.how = how.unwrap_or(i.how);
        i.excerpts = words.iter().map(|w| Text::plain(w, i.at)).collect();
        s.items.push(i);
    }
    if s.intro.is_empty() {
        let lines = [
            "It is late. Somewhere above you a door is closed, and then another, and then the building is as quiet as it ever gets. Your coat is still wet. Nobody has offered to take it, and you have not asked. The lamp over the table hums a little when it thinks that nobody is listening.",
            "You have been asked to sit at the end of a table and to say in one language what was said in another. That is all. Everybody has been very clear about this.",
            "There are two chairs on the other side of it. Neither of the people in them understands the other. Both of them understand you.",
        ];
        s.intro = lines.map(String::from).to_vec();
    }
    Arc::new(s)
}

/// Every paper there is, put on the table one after the other instead of what happened first.
pub fn show_all(n: &mut Night) -> Vec<usize> {
    let items: Vec<usize> = (0..n.script().items.len()).filter(|i| n.script().items[*i].how != How::Memory).collect();
    for (m, item) in n.moments.iter_mut().zip(&items) {
        m.what = Event::Shown { by: Who::Inspector, item: *item };
    }
    items
}

/// Four pieces to every line, six choices to every piece, and nothing short.
pub fn stretched(s: &Script) -> Arc<Script> {
    const MORE: [&str; 6] = [
        "whatever the superintendent of weights and measures has countersigned since",
        "and nobody in the neighbourhood misunderstood it at the time, I can promise that",
        "notwithstanding the representatives, their questionnaires and the weather we had",
        "because it was extraordinarily late and the storehouse keys were hanging there",
        "as I explained at considerable length to the gentleman with the wheelbarrow",
        "though the administration in its thoughtfulness remembers it quite differently",
    ];
    const LONG: usize = 92;
    let mut s = s.clone();
    let mut n = 0;
    let mut longer = |w: &mut String| {
        if w.contains('{') {
            return;
        }
        while w.len() < 50 {
            n += 1;
            let end = w.pop().filter(|c| !c.is_alphanumeric()).unwrap_or('.');
            *w = format!("{w}, {}{end}", MORE[n % MORE.len()]);
        }
        while w.len() > LONG {
            let at = w[..LONG].rfind(' ').unwrap_or(LONG);
            w.truncate(at);
            w.push('.');
        }
    };
    for l in &mut s.lines {
        if l.replies.is_empty() {
            while l.pieces.len() < 4 {
                let at = l.at;
                l.pieces.push(Piece {
                    text: Some(Text::plain("So it was.", at)),
                    soft: None,
                    sharp: None,
                    alts: vec![],
                    at,
                });
            }
            for p in &mut l.pieces {
                let at = p.at;
                if p.text.is_some() {
                    p.soft.get_or_insert_with(|| Text::plain("So it may have been", at));
                    p.sharp.get_or_insert_with(|| Text::plain("So it was, and you know it!", at));
                }
                while p.alts.len() < 2 {
                    p.alts.push(Text::plain("It was never so", at));
                }
            }
            while l.quiet.len() < 2 {
                l.quiet.push(Text::plain("Say less than that", l.at));
            }
        } else {
            while l.replies.len() < 5 {
                l.replies.push(Text::plain("I could not say", l.at));
            }
        }
        for p in &mut l.pieces {
            p.text
                .iter_mut()
                .chain(&mut p.soft)
                .chain(&mut p.sharp)
                .chain(&mut p.alts)
                .for_each(|t| longer(&mut t.words));
        }
        l.quiet.iter_mut().chain(&mut l.replies).for_each(|t| longer(&mut t.words));
    }
    for i in &mut s.items {
        i.excerpts.iter_mut().for_each(|t| longer(&mut t.words));
    }
    for b in &mut s.beats {
        b.texts.iter_mut().for_each(&mut longer);
    }
    Arc::new(s)
}

/// Everything wrong with the text on a page.
pub fn faults(c: &Canvas) -> Vec<String> {
    let mut out = vec![];
    let window = Rect::new(0.0, 0.0, c.w, c.h);
    let within = |a: Rect, b: Rect| {
        a.x >= b.x - 1.0 && a.y >= b.y - 1.0 && a.right() <= b.right() + 1.0 && a.bottom() <= b.bottom() + 1.0
    };
    let mut seen: Vec<(Rect, &Written)> = vec![];
    for t in &c.written {
        let shown = t.rect.cut(t.clip);
        if shown.w <= 0.0 || shown.h <= 0.0 {
            if !t.scrolls {
                out.push(format!("a line is not on the page at all: {:?}", t.rect));
            }
            continue;
        }
        if !within(t.rect, window) && !t.scrolls || !within(shown, window) {
            out.push(format!("a line runs out of the window: {:?}", t.rect));
        }
        if !t.scrolls && !within(t.rect, t.clip) {
            out.push(format!("a line is cut off: {:?} by {:?}", t.rect, t.clip));
        }
        if t.missing {
            out.push(format!("a letter is missing at {:?}", t.rect));
        }
        if t.broken {
            out.push(format!("a word is cut in two at {:?}", t.rect));
        }
        for (order, r) in &c.fields {
            let r = r.cut(shown);
            if *order > t.order && r.w > 1.0 && r.h > 1.0 {
                out.push(format!("a line is covered: {:?} by {r:?}", t.rect));
            }
        }
        for (r, o) in &seen {
            let both = r.cut(shown);
            if o.block != t.block && both.w > 1.0 && both.h > 1.0 {
                out.push(format!("two lines overlap: {r:?} and {shown:?}"));
            }
        }
        seen.push((shown, t));
    }
    out
}
