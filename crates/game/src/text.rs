//! The same night without a picture: the talk so far as a page of text, and every choice of the line
//! on the table at once. For slow machines, and for people who would rather read.

use crate::play::*;
use crate::ui::*;
use interp_gfx::*;
use interp_sim::*;

impl Play {
    pub(crate) fn page_of_text(&mut self, ui: &mut Ui, leave: &mut Leave) {
        let (w, h, u) = (ui.c.w, ui.c.h, ui.u);
        let bar = 54.0 * ui.small();
        let panel = if self.choosing() { self.panel(ui, h - bar, leave) } else { 100.0 * u };
        self.feed(ui, Rect::new(0.0, bar, w, h - bar - panel));
        if !self.choosing() {
            self.waiting(ui, Rect::new(0.0, h - panel, w, panel), leave);
        }
        self.bar(ui, Rect::new(0.0, 0.0, w, bar));
    }

    fn bar(&mut self, ui: &mut Ui, r: Rect) {
        let size = ui.u;
        ui.u = ui.small();
        let u = ui.u;
        ui.c.fill(r, ink::INK);
        ui.rule(r.x + 20.0 * u, r.right() - 20.0 * u, r.bottom() - 2.0 * u, 1.8 * u, ink::RULE, 11);
        self.clock_and_light(ui, 30.0 * u, r.h * 0.5 - u);
        self.always(ui, r.w - 22.0 * u, r.h * 0.5 - u);
        ui.u = size;
    }

    /// The talk so far, newest at the bottom.
    fn feed(&mut self, ui: &mut Ui, r: Rect) {
        let u = ui.u;
        if ui.over(r) || ui.key(Key::PageUp) || ui.key(Key::PageDown) {
            self.scroll += ui.input.wheel * 90.0 * u;
            self.scroll += ui.key(Key::PageUp) as u8 as f32 * r.h * 0.8;
            self.scroll -= ui.key(Key::PageDown) as u8 as f32 * r.h * 0.8;
        }
        self.scroll = self.scroll.max(0.0);
        ui.c.push_scroll(r);
        let column = (980.0 * u).min(r.w - 60.0 * u);
        let left = (r.w - column) * 0.5;
        let label = 128.0 * u;
        let (tx, tw) = (left + label, column - label);
        let mut y = r.bottom() - 22.0 * u + self.scroll;
        if self.night.turn == 0 && self.choosing() {
            // How to play, in the empty space before anything has been said.
            let tips = [
                "What they say comes to you in pieces. For each piece, choose what comes out: click, or use the arrow keys.",
                "The whole sentence is at the bottom, before you say it.",
                "Names with dots under them are heard by everyone, whatever you say. So is how long you talk.",
            ];
            let s = ui.style(SERIF, 19.0, ink::PLAIN);
            let tips: Vec<Layout> =
                tips.iter().map(|t| layout(ui.fonts, &[Span::new(t, s)], column, 1.4, Align::Center)).collect();
            let tall: f32 = tips.iter().map(|l| l.h + 10.0 * u).sum();
            let mut y = r.y + (r.h - tall).max(0.0) * 0.5;
            for l in tips {
                if y + l.h <= r.bottom() {
                    ui.c.text(&l, left, y);
                }
                y += l.h + 10.0 * u;
            }
        }
        // The line on the table is drawn below, not here.
        let end = if self.choosing() { self.seen - 1 } else { (self.seen + 1).min(self.night.moments.len()) };
        let mut reached_top = true;
        for i in (0..end).rev() {
            if y < r.y {
                reached_top = false;
                break;
            }
            let m = &self.night.moments[i];
            let now = i == self.seen;
            let into = self.into;
            let arrive = move |t: Option<&f32>| match t {
                Some(t) if now => ((into - t) * 14.0).clamp(0.0, 1.0),
                _ => 1.0,
            };
            let it = ui.style(ITALIC, 18.0, ink::PLAIN);
            // Who, on the left; what, on the right; and when each word of it comes.
            let (who, color, l, times): (&str, Color, Layout, Vec<f32>) = match &m.what {
                Event::Said { by, to, pieces, .. } => {
                    let c = language(*by);
                    let s = ui.style(SERIF, 21.0, c);
                    let mut spans = Vec::new();
                    let looks: Vec<String> =
                        pieces.iter().flat_map(|p| p.shows.iter()).map(|x| format!("({}) ", showing(*x))).collect();
                    for p in pieces {
                        spans.extend(with_names(&self.night, &p.words, s));
                        spans.push(Span::new(" ", s));
                    }
                    spans.extend(looks.iter().map(|l| Span::new(l, it)));
                    let who = match (by, to) {
                        (Who::Prisoner, Who::Interpreter) => "Prisoner,\nto you",
                        (Who::Prisoner, _) => "Prisoner",
                        (_, Who::Interpreter) => "Inspector,\nto you",
                        _ => "Inspector",
                    };
                    (who, c, ui.lay(&spans, tw, 1.4), self.arrivals(pieces).concat())
                }
                Event::Told { to, pieces, quiet, .. } => {
                    let words = joined(&pieces.iter().collect::<Vec<_>>());
                    let under;
                    let mut spans = if words.is_empty() {
                        vec![Span::new("You say nothing.", it)]
                    } else {
                        with_names(&self.night, &words, ui.style(SERIF, 21.0, language(*to)))
                    };
                    if let Some(q) = quiet {
                        under = format!("  (Under your breath, to {}: {})", pronoun(to.other()), q.words);
                        spans.push(Span::new(&under, it));
                    }
                    ("You", ink::QUIET, ui.lay(&spans, tw, 1.4), vec![])
                }
                Event::Voice { to, words, .. } => {
                    let s = ui.style(SERIF, 21.0, language(*to));
                    let l = ui.lay(&with_names(&self.night, &words.words, s), tw, 1.4);
                    ("You", ink::QUIET, l, vec![])
                }
                Event::Did { text, .. } => ("", ink::PLAIN, ui.lay(&[Span::new(text, it)], tw, 1.36), vec![]),
                Event::Silence { who } => ("", ink::PLAIN, ui.lay(&[Span::new(&silence(*who), it)], tw, 1.36), vec![]),
                Event::Tape(on) => {
                    ("", ink::PLAIN, ui.lay(&[Span::new(click(*on), it.color(ink::RED))], tw, 1.36), vec![])
                }
                Event::Shown { item, .. } => {
                    let wide = tw.min(620.0 * u);
                    let h = crate::sheets::slip(ui, &self.night, *item, tx, None, wide, 0.0, 0.0);
                    y -= h + 26.0 * u;
                    crate::sheets::slip(
                        ui,
                        &self.night,
                        *item,
                        tx,
                        Some(y),
                        wide,
                        crate::sheets::lie(*item) * 0.6,
                        0.0,
                    );
                    continue;
                }
            };
            let s = ui.style(MEDIUM, 15.0, color);
            let name = ui.lay(&[Span::new(who, s)], label, 1.3);
            // A name that is taller than its line still gets its room.
            y -= l.h.max(name.h + 5.0 * u) + 16.0 * u;
            // They do it first, and then it stands there.
            let there = if who.is_empty() { self.noted(i) } else { 1.0 };
            let word =
                |g: &Placed| g.color.alpha(there * arrive(times.get((g.word as usize).min(times.len().max(1) - 1))));
            ui.c.text_as(&l, tx, y, word);
            ui.c.text(&name, left, y + 5.0 * u);
        }
        if reached_top && y > r.y + 30.0 * u {
            self.scroll = (self.scroll - (y - r.y - 30.0 * u)).max(0.0);
        }
        ui.c.pop_scroll();
    }

    fn waiting(&mut self, ui: &mut Ui, r: Rect, leave: &mut Leave) {
        let u = ui.u;
        if self.seen >= self.night.moments.len() && self.night.over() {
            let b = Rect::new((r.w - 260.0 * u) * 0.5, r.y + 24.0 * u, 260.0 * u, 50.0 * u);
            if ui.button(id(&[9]), b, "The night is over", "Enter", true) || ui.go() {
                *leave = Leave::Ended;
            }
        } else {
            self.how_to_go_on(ui, (r.x, r.right()), r.bottom() - 26.0 * u);
        }
    }

    /// The line on the table. Returns how much height it takes.
    fn panel(&mut self, ui: &mut Ui, room: f32, leave: &mut Leave) -> f32 {
        let full = ui.u;
        let cur = self.night.current.clone().unwrap();
        self.choose_with_keys(ui, &cur);
        self.places.clear();
        // Long lines get slightly smaller type rather than running off the screen.
        for k in [1.0, 0.95, 0.9, 0.86, 0.83] {
            if k < 1.0 && full * k < 0.7 {
                break;
            }
            ui.u = full * k;
            let (h, broken) = self.panel_at(ui, &cur, k, None, leave);
            if h <= room * 0.74 && !broken || h <= room * 0.93 && !broken && k < 0.85 {
                self.panel_at(ui, &cur, k, Some(ui.c.h - h), leave);
                ui.u = full;
                return h;
            }
        }
        // And when that is not enough, the choices of one piece at a time.
        ui.u = full;
        self.turn_on_ink(ui, &cur, room * 0.93, leave)
    }

    /// Measure when `top` is None, draw and react otherwise. Says how tall it is, and whether a word
    /// had to be cut in two.
    fn panel_at(&mut self, ui: &mut Ui, cur: &Current, k: f32, top: Option<f32>, leave: &mut Leave) -> (f32, bool) {
        let u = ui.u;
        let w = ui.c.w;
        let draw = top.is_some();
        let y0 = top.unwrap_or(0.0);
        let mut broken = false;
        if draw {
            ui.c.cut(Rect::new(-20.0 * u, y0, w + 40.0 * u, ui.c.h - y0 + 20.0 * u), ink::INK, 1.0, 40.0, 3);
            ui.rule(20.0 * u, w - 20.0 * u, y0 + 1.0 * u, 3.0 * u, language(cur.by), 13);
        }
        // The page gets wider before its letters get smaller.
        let wide = (1360.0 * u / (k * k)).min(w - 60.0 * ui.fit);
        let left = (w - wide) * 0.5;
        let mut y = y0 + 16.0 * u;

        // Who is talking, and how it looks.
        let mut head = String::from(match (cur.by, cur.to) {
            (Who::Prisoner, Who::Interpreter) => "The prisoner, to you, in Veluan",
            (Who::Prisoner, _) => "The prisoner, in Veluan",
            (_, Who::Interpreter) => "The inspector, to you",
            _ => "The inspector, in Haskan",
        });
        for s in cur.pieces.iter().filter_map(|p| p.text.as_ref()).flat_map(|t| &t.shows) {
            head += &format!(". {}", capital(showing(*s)));
        }
        let s = ui.style(MEDIUM, 15.0, language(cur.by));
        let l = ui.lay(&[Span::new(&head, s)], wide, 1.3);
        if draw {
            ui.c.text(&l, left, y);
        }
        y += l.h + 9.0 * u;

        if !cur.replies.is_empty() {
            y = self.replies(ui, cur, left, y, wide, draw, leave);
            return (y - y0, false);
        }

        // One column for each piece.
        let n = cur.pieces.len().max(1) as f32;
        let gap = 22.0 * u;
        let col = ((wide - gap * (n - 1.0)) / n).min(560.0 * u / (k * k));
        let other = cur.by.other();
        let lit = language(other);
        let mut tall = 0.0f32;
        let heads: Vec<Layout> = cur
            .pieces
            .iter()
            .map(|p| match &p.text {
                Some(t) => {
                    let s = ui.style(SERIF, 22.0, language(cur.by));
                    ui.lay(&with_names(&self.night, &t.words, s), col - 20.0 * u, 1.34)
                }
                None => {
                    let s = ui.style(ITALIC, 20.0, ink::PLAIN);
                    ui.lay(&[Span::new("Something nobody said", s)], col - 20.0 * u, 1.34)
                }
            })
            .collect();
        broken |= heads.iter().any(|l| l.broken > 0);
        let head_h = heads.iter().map(|l| l.h).fold(0.0, f32::max);
        for (i, l) in heads.iter().enumerate() {
            let x = left + i as f32 * (col + gap);
            if draw {
                ui.c.text(l, x + 12.0 * u, y);
                let (c, k) = if i == self.focus { (language(cur.by), 3.4) } else { (ink::RULE, 1.8) };
                ui.rule(x, x + col, y + head_h + 9.0 * u, k * u, c, i as u32);
            }
            let mut oy = y + head_h + 17.0 * u;
            for (k, o) in self.options(cur, i).into_iter().enumerate() {
                let own = matches!(o.does, Does::Pick(Pick::AsIs | Pick::Omit));
                let s = ui.style(if own { ITALIC } else { SERIF }, 18.0, if o.chosen { lit } else { ink::PLAIN });
                let mut spans = if own { vec![Span::new(&o.words, s)] } else { with_names(&self.night, &o.words, s) };
                if !o.tag.is_empty() {
                    spans.push(Span::new("   ", s));
                    spans.push(Span::new(o.tag, ui.style(ITALIC, 15.0, ink::QUIET)));
                }
                let l = ui.lay(&spans, col - 26.0 * u, 1.3);
                broken |= l.broken > 0;
                let row = Rect::new(x, oy, col, l.h + 8.0 * u);
                let key = (i == self.focus).then_some(k);
                let id = id(&[20, cur.moment as u64, i as u64, k as u64]);
                if draw && self.choice_row(ui, row, &l, &o, lit, key, id) {
                    self.take(i, o.does);
                }
                oy += row.h + 1.0 * u;
            }
            tall = tall.max(oy);
        }
        y = tall + 10.0 * u;

        if !cur.quiet.is_empty() {
            let stop = cur.pieces.len();
            let s = ui.style(ITALIC, 16.0, if self.focus == stop { language(cur.by) } else { ink::PLAIN });
            let intro = format!("Under your breath, to {}", pronoun(cur.by));
            let small = ui.style(SERIF, 14.0, ink::QUIET);
            let l = ui.lay(&[Span::new(&intro, s), Span::new("  W", small)], wide, 1.36);
            if draw {
                ui.c.text(&l, left, y + 5.0 * u);
            }
            let mut x = left + l.w + 16.0 * u;
            for (k, o) in self.options(cur, stop).into_iter().enumerate() {
                let words = if k == 0 { "Nothing" } else { &o.words };
                let s = ui.style(SERIF, 17.0, if o.chosen { language(cur.by) } else { ink::PLAIN });
                let l = ui.lay(&with_names(&self.night, words, s), wide - 24.0 * u, 1.3);
                if x + l.w + 24.0 * u > left + wide {
                    x = left;
                    y += 38.0 * u;
                }
                let r = Rect::new(x, y, l.w + 22.0 * u, l.h + 9.0 * u);
                if draw {
                    let hot = ui.over(r);
                    let warm = ui.warmth(id(&[30, cur.moment as u64, k as u64]), hot);
                    let c = if o.chosen { language(cur.by) } else { ink::RULE.mix(ink::PLAIN, warm) };
                    ui.frame(r, c, 1.7 * u, 30 + k as u32);
                    ui.c.text(&l, x + 11.0 * u, y + 4.5 * u);
                    if ui.clicked(r) {
                        self.take(stop, o.does);
                    }
                }
                x += r.w + 12.0 * u;
                y += r.h - 32.0 * u;
            }
            y += 44.0 * u;
            if self.quiet.is_none() && self.first_whisper(cur) {
                let l = ui.lay(&[Span::new(&crate::room::who_hears(cur.by), s.color(ink::PLAIN))], wide, 1.36);
                if draw {
                    ui.c.text(&l, left, y - 6.0 * u);
                }
                y += l.h;
            }
        }

        // What will come out of your mouth.
        let told = self.told(cur);
        let side = 300.0 * u;
        let say_w = wide - side - 40.0 * u;
        let words = joined(&told);
        let l = if words.is_empty() {
            ui.lay(&[Span::new("You say nothing at all.", ui.style(ITALIC, 23.0, ink::PLAIN))], say_w, 1.36)
        } else {
            ui.lay(&with_names(&self.night, &words, ui.style(SERIF, 25.0, lit)), say_w, 1.36)
        };
        broken |= l.broken > 0;
        let note = self.carries(cur, &told);
        let nl = ui.lay(&[Span::new(&note, ui.style(ITALIC, 16.0, ink::PLAIN))], say_w, 1.36);
        let nh = if note.is_empty() { 0.0 } else { nl.h + 6.0 * u };
        let block = (l.h + nh + 38.0 * u).max(134.0 * u);
        if draw {
            ui.rule(left, left + wide, y, 1.8 * u, ink::RULE, 17);
            let s = ui.style(MEDIUM, 15.0, ink::QUIET);
            ui.text(you_tell(other), s, left, y + 10.0 * u, say_w);
            ui.c.text(&l, left, y + 34.0 * u);
            if !note.is_empty() {
                ui.c.text(&nl, left, y + 34.0 * u + l.h + 6.0 * u);
            }
            let x = left + wide - side;
            // Everyone can see how long it takes.
            let about = self.about_lengths(ui, cur, side, Align::Left);
            ui.c.text(&about, x, y + 10.0 * u);
            self.lengths(ui, cur, x, y + 52.0 * u);
            // At the foot of the window, where it is for answers as well, however much you say.
            let foot = (y + block - 52.0 * u).min(ui.c.h - 70.0 * u).max(y + 82.0 * u);
            if self.say_button(ui, cur, Rect::new(x, foot, side, 46.0 * u)) {
                *leave = Leave::Spoke;
            }
        }
        (y + block + 18.0 * u - y0, broken)
    }

    /// One line to choose, with the key that chooses it if there is one now. Returns whether it was clicked.
    #[allow(clippy::too_many_arguments)]
    fn choice_row(&self, ui: &mut Ui, row: Rect, l: &Layout, o: &Opt, lit: Color, key: Option<usize>, id: u64) -> bool {
        let u = ui.u;
        let hot = ui.over(row) && !o.chosen;
        let warm = ui.warmth(id, hot);
        let y = row.y + 4.0 * u;
        if o.chosen {
            ui.notch(row.x + 4.0 * u, y + l.rows[0].base - 5.5 * u, lit);
        } else if let Some(n) = key {
            let n = ui.lay(&[Span::new(&(n + 1).to_string(), ui.style(SERIF, 15.0, ink::QUIET))], 90.0 * u, 1.3);
            ui.c.text(&n, row.x + 8.0 * u - n.w, y + l.rows[0].base - n.rows[0].base);
        }
        ui.c.text(l, row.x + 16.0 * u, y);
        if warm > 0.0 {
            let end = l.rows.last().unwrap();
            let (a, b) = (row.x + 14.0 * u, row.x + 18.0 * u + end.w);
            ui.rule(a, b, y + end.base + 5.5 * u, 1.8 * u, ink::PLAIN.alpha(warm), id as u32);
        }
        ui.clicked(row)
    }

    /// Something said to you, that only you can answer.
    #[allow(clippy::too_many_arguments)]
    fn replies(
        &mut self,
        ui: &mut Ui,
        cur: &Current,
        left: f32,
        top: f32,
        wide: f32,
        draw: bool,
        leave: &mut Leave,
    ) -> f32 {
        let u = ui.u;
        let mut y = top;
        let all: Vec<&Live> = cur.pieces.iter().filter_map(|p| p.text.as_ref()).collect();
        let s = ui.style(SERIF, 25.0, language(cur.by));
        let l = ui.lay(&with_names(&self.night, &joined(&all), s), wide, 1.36);
        if draw {
            ui.c.text(&l, left, y);
        }
        y += l.h + 16.0 * u;

        // When a lie is caught, the game shows what caught it.
        if let Some(a) = self.night.accusations.iter().find(|a| a.moment == cur.moment) {
            let top = draw.then_some(y);
            y += crate::sheets::evidence(ui, &self.night, a, left, top, wide, 38.0, self.rise) + 20.0 * u;
        }

        let side = 300.0 * u;
        for (i, o) in self.options(cur, 0).into_iter().enumerate() {
            let s = ui.style(SERIF, 20.0, if o.chosen { language(cur.by) } else { ink::PLAIN });
            let l = ui.lay(&with_names(&self.night, &o.words, s), wide - side - 40.0 * u, 1.34);
            let row = Rect::new(left, y, wide - side - 20.0 * u, l.h + 11.0 * u);
            let id = id(&[50, cur.moment as u64, i as u64]);
            if draw && self.choice_row(ui, row, &l, &o, language(cur.by), Some(i), id) {
                self.take(0, o.does);
            }
            y += row.h + 3.0 * u;
        }
        if draw {
            let b = Rect::new(left + wide - side, y - 50.0 * u, side, 46.0 * u);
            if self.say_button(ui, cur, b) {
                *leave = Leave::Spoke;
            }
        }
        // The button is as far from the edge as it is for pieces.
        y + 20.0 * u
    }
}
