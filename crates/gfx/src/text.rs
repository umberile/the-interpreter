//! Lays out paragraphs of mixed styles: breaking, kerning, alignment, and
//! knowing afterwards which words are where.

use crate::font::Font;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub [f32; 4]);

impl Color {
    /// From 0xRRGGBB as seen on screen.
    pub const fn hex(v: u32) -> Color {
        Color([((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0])
    }
    pub const fn alpha(self, a: f32) -> Color {
        Color([self.0[0], self.0[1], self.0[2], self.0[3] * a])
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |i: usize| self.0[i] + (o.0[i] - self.0[i]) * t;
        Color([m(0), m(1), m(2), m(3)])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct FontId(pub u8);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub font: FontId,
    pub size: f32,
    pub color: Color,
}

impl Style {
    pub const fn new(font: FontId, size: f32, color: Color) -> Style {
        Style { font, size, color }
    }
    pub const fn color(mut self, c: Color) -> Style {
        self.color = c;
        self
    }
}

pub struct Span<'a> {
    pub text: &'a str,
    pub style: Style,
    /// Prick a row of dots under it.
    pub under: bool,
    /// Something the caller can find again. 0 is nothing.
    pub tag: u32,
}

impl<'a> Span<'a> {
    pub fn new(text: &'a str, style: Style) -> Span<'a> {
        Span { text, style, under: false, tag: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub font: FontId,
    pub glyph: u16,
    pub size: f32,
    pub color: Color,
    pub x: f32,
    /// Baseline.
    pub y: f32,
    /// Which word of the text it belongs to, counting everything between spaces.
    pub word: u32,
    pub letter: char,
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub tag: u32,
    pub under: Option<Color>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub base: f32,
}

/// One line of a laid out text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub base: f32,
    pub size: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub glyphs: Vec<Placed>,
    pub marks: Vec<Mark>,
    pub rows: Vec<Row>,
    pub w: f32,
    pub h: f32,
    pub lines: usize,
    /// How many times a word had to be cut because it was wider than the column.
    pub broken: usize,
}

impl Layout {
    /// Lines `a` to `b` by themselves, starting at the top.
    pub fn slice(&self, a: usize, b: usize) -> Layout {
        let b = b.min(self.rows.len());
        if a >= b {
            return Layout::default();
        }
        let (top, end) = (self.rows[a].y, self.rows[b - 1].y + self.rows[b - 1].h);
        let within = |y: f32| y > top && y < end;
        Layout {
            glyphs: self.glyphs.iter().filter(|g| within(g.y)).map(|g| Placed { y: g.y - top, ..*g }).collect(),
            marks: self
                .marks
                .iter()
                .filter(|m| within(m.base))
                .map(|m| Mark { y: m.y - top, base: m.base - top, ..*m })
                .collect(),
            rows: self.rows[a..b].iter().map(|r| Row { y: r.y - top, base: r.base - top, ..*r }).collect(),
            // As wide as all of it, so that it stands in the same place whichever part is shown.
            w: self.w,
            h: end - top,
            lines: b - a,
            broken: 0,
        }
    }
    /// Where the words with this tag are, one box for each line they are on.
    pub fn boxes(&self, tag: u32) -> impl Iterator<Item = &Mark> {
        self.marks.iter().filter(move |m| m.tag == tag)
    }
}

#[derive(Clone, Copy)]
struct Item {
    font: FontId,
    glyph: u16,
    size: f32,
    color: Color,
    x: f32,
    w: f32,
    space: bool,
    breaks: bool,
    hard: bool,
    span: usize,
    word: u32,
    letter: char,
}

/// Lay out spans one after another in a column `width` wide.
/// `leading` is the line height as a multiple of the text size.
pub fn layout(fonts: &[Font], spans: &[Span], width: f32, leading: f32, align: Align) -> Layout {
    layout_beside(fonts, spans, width, leading, align, (0, 0.0))
}

/// The same, with every line about as long as the others: no single word is left over at the end.
pub fn layout_even(fonts: &[Font], spans: &[Span], width: f32, leading: f32, align: Align) -> Layout {
    let items = items(fonts, spans);
    let (mut lines, broken) = break_lines(&items, width, (0, 0.0));
    let (n, mut narrow, mut wide) = (lines.len(), 0.0, width);
    while n > 1 && broken == 0 && wide - narrow > 4.0 {
        let middle = (narrow + wide) * 0.5;
        let (other, broken) = break_lines(&items, middle, (0, 0.0));
        if other.len() == n && broken == 0 {
            (lines, wide) = (other, middle);
        } else {
            narrow = middle;
        }
    }
    place(fonts, spans, &items, lines, broken, width, leading, align, (0, 0.0))
}

/// The same, with the first lines moved aside to leave room for something: how many, and how far.
pub fn layout_beside(
    fonts: &[Font],
    spans: &[Span],
    width: f32,
    leading: f32,
    align: Align,
    beside: (usize, f32),
) -> Layout {
    let items = items(fonts, spans);
    let (lines, broken) = break_lines(&items, width, beside);
    place(fonts, spans, &items, lines, broken, width, leading, align, beside)
}

/// Every letter one after another, as if there were only one line.
fn items(fonts: &[Font], spans: &[Span]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let (mut word, mut in_word) = (0, false);
    let mut x = 0.0;
    let mut last: Option<(FontId, u16, f32)> = None;
    for (si, s) in spans.iter().enumerate() {
        let f = &fonts[s.style.font.0 as usize];
        for c in s.text.chars() {
            let g = f.glyph(if c == '\n' { ' ' } else { c });
            if let Some((pf, pg, ps)) = last {
                if pf == s.style.font && ps == s.style.size {
                    x += f.kern(pg, g) * s.style.size;
                }
            }
            let w = if c == '\n' { 0.0 } else { f.advance(g) * s.style.size };
            let space = c == ' ' || c == '\n';
            word += (space && in_word) as u32;
            in_word = !space;
            items.push(Item {
                font: s.style.font,
                glyph: g,
                size: s.style.size,
                color: s.style.color,
                x,
                w,
                space,
                breaks: c == ' ' || c == '-',
                hard: c == '\n',
                span: si,
                word,
                letter: c,
            });
            x += w;
            last = Some((s.style.font, g, s.style.size));
        }
    }
    items
}

/// Which letters stand on which line, and how many words had to be cut.
fn break_lines(items: &[Item], width: f32, beside: (usize, f32)) -> (Vec<(usize, usize)>, usize) {
    let aside = |line: usize| if line < beside.0 { beside.1 } else { 0.0 };
    // Break greedily at the last place that fits.
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    let mut good: Option<usize> = None;
    let mut broken = 0;
    let mut i = 0;
    while i < items.len() {
        let it = items[i];
        if it.hard {
            lines.push((start, i));
            start = i + 1;
            good = None;
            i += 1;
            continue;
        }
        if !it.space && it.x + it.w - items[start].x > width - aside(lines.len()) && i > start {
            broken += good.is_none() as usize;
            let end = good.unwrap_or(i);
            lines.push((start, end));
            start = end;
            while start < items.len() && items[start].space && !items[start].hard && start <= i {
                start += 1;
            }
            good = None;
            i = start;
            continue;
        }
        if it.breaks {
            good = Some(i + 1);
        }
        i += 1;
    }
    if start < items.len() || lines.is_empty() {
        lines.push((start, items.len()));
    }
    (lines, broken)
}

#[allow(clippy::too_many_arguments)]
fn place(
    fonts: &[Font],
    spans: &[Span],
    items: &[Item],
    lines: Vec<(usize, usize)>,
    broken: usize,
    width: f32,
    leading: f32,
    align: Align,
    beside: (usize, f32),
) -> Layout {
    let aside = |line: usize| if line < beside.0 { beside.1 } else { 0.0 };
    let mut out = Layout { lines: lines.len(), broken, ..Default::default() };
    let mut y = 0.0;
    let fallback = spans.first().map(|s| (s.style.font, s.style.size)).unwrap_or((FontId(0), 16.0));
    for (line, (a, mut b)) in lines.into_iter().enumerate() {
        while b > a && items[b - 1].space {
            b -= 1;
        }
        let row = &items[a..b];
        let (mut ascent, mut descent, mut size) = (0.0f32, 0.0f32, 0.0f32);
        for (font, s) in row.iter().map(|i| (i.font, i.size)).chain(row.is_empty().then_some(fallback)) {
            let f = &fonts[font.0 as usize];
            ascent = ascent.max(f.ascent * s);
            descent = descent.max(f.descent * s);
            size = size.max(s);
        }
        let height = size * leading;
        let base = y + (height - ascent - descent) * 0.5 + ascent;
        let x0 = row.first().map(|i| i.x).unwrap_or(0.0);
        let w = row.last().map(|i| i.x + i.w - x0).unwrap_or(0.0);
        let shift = match align {
            Align::Left => aside(line),
            Align::Center => (width - w) * 0.5,
            Align::Right => width - w,
        };
        let mut open: Option<(usize, f32)> = None;
        let mut close = |open: &mut Option<(usize, f32)>, end: f32| {
            if let Some((si, from)) = open.take() {
                let s = &spans[si];
                if s.tag != 0 || s.under {
                    out.marks.push(Mark {
                        tag: s.tag,
                        under: s.under.then_some(s.style.color),
                        x: from,
                        y,
                        w: end - from,
                        h: height,
                        base,
                    });
                }
            }
        };
        for it in row {
            let gx = it.x - x0 + shift;
            if open.is_none_or(|(s, _)| s != it.span) {
                close(&mut open, gx);
                open = Some((it.span, gx));
            }
            if !it.space {
                out.glyphs.push(Placed {
                    font: it.font,
                    glyph: it.glyph,
                    size: it.size,
                    color: it.color,
                    x: gx,
                    y: base,
                    word: it.word,
                    letter: it.letter,
                });
            }
        }
        close(&mut open, w + shift);
        out.w = out.w.max(w);
        out.rows.push(Row { x: shift, y, w, h: height, base, size });
        y += height;
    }
    out.h = y;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> Vec<Font> {
        vec![Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf"))]
    }
    fn style() -> Style {
        Style::new(FontId(0), 20.0, Color::hex(0xffffff))
    }

    #[test]
    fn lines_fit_and_lose_nothing() {
        let f = fonts();
        let text = "I told you. The boat was tied when I left it, and it was tied when the bell went.";
        for width in [60.0, 133.0, 250.0, 900.0] {
            let l = layout(&f, &[Span::new(text, style())], width, 1.4, Align::Left);
            assert_eq!(l.glyphs.len(), text.chars().filter(|c| *c != ' ').count());
            assert!(l.w <= width + 0.5, "{} in {width}", l.w);
            assert!((l.h - l.lines as f32 * 28.0).abs() < 0.01);
        }
    }

    #[test]
    fn a_word_too_long_for_the_line_is_cut_not_lost() {
        let f = fonts();
        let l = layout(&f, &[Span::new("Unverzagtheitlichkeit", style())], 40.0, 1.0, Align::Left);
        assert_eq!(l.glyphs.len(), 21);
        assert!(l.lines > 1);
        assert_eq!(l.broken, l.lines - 1);
    }

    #[test]
    fn tagged_words_can_be_found_again_across_a_break() {
        let f = fonts();
        let mut s = Span::new("two words", style());
        s.tag = 7;
        let l = layout(&f, &[Span::new("Before ", style()), s, Span::new(" after", style())], 110.0, 1.0, Align::Left);
        let marks: Vec<_> = l.marks.iter().filter(|m| m.tag == 7).collect();
        assert_eq!(marks.len(), 2, "one box on each line");
        assert!(marks[0].y < marks[1].y);
    }

    #[test]
    fn room_can_be_left_beside_the_first_lines() {
        let f = fonts();
        let text = "The boat was tied when I left it, and it was tied when the bell went, and not before that.";
        let l = layout_beside(&f, &[Span::new(text, style())], 260.0, 1.4, Align::Left, (2, 90.0));
        assert!(l.rows[0].x == 90.0 && l.rows[1].x == 90.0 && l.rows[2].x == 0.0);
        assert!(l.rows.iter().all(|r| r.x + r.w <= 260.5));
        assert_eq!(l.glyphs.last().unwrap().word as usize, text.split(' ').count() - 1);
    }

    #[test]
    fn no_word_is_left_over_when_lines_are_made_even() {
        let f = fonts();
        let text = "The boat was tied when I left it, and it was tied when the bell went, and not before that. No.";
        for width in [190.0, 333.0, 420.0, 700.0] {
            let one = layout(&f, &[Span::new(text, style())], width, 1.4, Align::Left);
            let even = layout_even(&f, &[Span::new(text, style())], width, 1.4, Align::Left);
            assert_eq!((one.lines, one.glyphs.len()), (even.lines, even.glyphs.len()));
            assert!(even.w <= one.w + 0.01);
            let last = |l: &Layout| l.rows.last().unwrap().w / l.w;
            assert!(last(&even) >= last(&one) - 0.01);
            assert!(even.lines == 1 || last(&even) > 0.45, "{width}: {}", last(&even));
        }
    }

    #[test]
    fn a_text_can_be_carried_over_to_the_next_page() {
        let f = fonts();
        let text = "The boat was tied when I left it, and it was tied when the bell went, and not before that.";
        let l = layout(&f, &[Span::new(text, style())], 200.0, 1.4, Align::Left);
        let (a, b) = (l.slice(0, 2), l.slice(2, 99));
        assert_eq!(a.glyphs.len() + b.glyphs.len(), l.glyphs.len());
        assert!((a.h + b.h - l.h).abs() < 0.01 && b.rows[0].y == 0.0);
    }

    #[test]
    fn hard_breaks_and_empty_lines_count() {
        let f = fonts();
        let l = layout(&f, &[Span::new("a\n\nb", style())], 500.0, 1.0, Align::Left);
        assert_eq!(l.lines, 3);
    }
}
