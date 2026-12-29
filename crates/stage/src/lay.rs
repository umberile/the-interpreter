//! How a print is laid out: what of the room is in it, how much is printed round the window, and how fine. Only
//! arithmetic, so that it can be asked about any window without a graphics card.

/// How much more is printed than the window shows, on each side, as a part of its width and height.
pub const MARGIN: [f32; 2] = [0.045, 0.035];
/// Part of the window's height kept dark below the table for the text, unless `lower` says otherwise.
pub const LOWER: f32 = 0.2;
/// What has to be in the picture whatever the window's shape: from the top of the clock to the near edge of the
/// table, and from the prisoner's hands to the inspector's elbow. Centimetres at the people's distance.
const TOP: f32 = 53.0;
const FRONT: f32 = -5.0;
const WIDE: f32 = 114.0;

/// Left, right, bottom and top of the window, in centimetres at the people's distance.
pub fn window(w: f32, h: f32, lower: f32) -> [f32; 4] {
    let mut high = (TOP - FRONT) / (1.0 - lower.clamp(0.0, 0.6));
    let need = WIDE * h / w;
    let more = (need - high).max(0.0);
    high += more;
    // a tall window gives most of what is left over to the text
    let top = TOP + more * 0.3;
    let half = high * w / h * 0.5;
    [-half, half, top - high, top]
}

/// How much work a print is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Quality {
    /// For a computer without a graphics card: a small print, much enlarged.
    Draft,
    /// One sample for each pixel of a slightly smaller print.
    Low,
    /// One sample for each pixel of a common screen.
    Fair,
    /// One sample for each pixel.
    Medium,
    /// Up to four samples for each pixel, fewer on large windows.
    High,
}
impl Quality {
    pub const ALL: [Quality; 5] = [Quality::Draft, Quality::Low, Quality::Fair, Quality::Medium, Quality::High];
    pub fn name(self) -> &'static str {
        ["draft", "low", "fair", "medium", "high"][self as usize]
    }
    pub fn named(name: &str) -> Option<Quality> {
        Quality::ALL.into_iter().find(|q| q.name() == name)
    }
    pub fn shadow(self) -> u32 {
        [768, 1024, 1280, 1536, 2048][self as usize]
    }
    /// Rows of the window the print is made for at most; taller windows get an enlarged print.
    fn rows(self) -> f32 {
        [600.0, 800.0, 1080.0, 1440.0, 2160.0][self as usize]
    }
}

/// Samples a print may have in all: it bounds the time and the memory, four a pixel up to 1920 by 1200.
const MOST: f32 = 12.5e6;
/// Places of edges are kept in thirteen bits, and the last one means that there is none.
const LONGEST: f32 = 8190.0;

/// The layout of one print.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lay {
    /// The window in pixels.
    pub size: (u32, u32),
    pub margin: [f32; 2],
    pub lower: f32,
    pub quality: Quality,
    /// The longest side of a texture on this card.
    pub longest: u32,
}
impl Lay {
    /// Pixels of the window printed on each side of it.
    pub fn margins(&self) -> (u32, u32) {
        let f = |k: usize, n: u32| (n as f32 * self.margin[k]).ceil() as u32;
        (f(0, self.size.0), f(1, self.size.1))
    }
    fn whole(&self) -> (f32, f32) {
        let m = self.margins();
        ((self.size.0 + 2 * m.0) as f32, (self.size.1 + 2 * m.1) as f32)
    }
    /// Print pixels for each pixel of the window. One, unless the window is larger than this quality goes.
    pub fn scale(&self) -> f32 {
        let (w, h) = self.whole();
        let long = LONGEST.min(self.longest as f32);
        (self.quality.rows() / self.size.1 as f32).min((MOST / (w * h)).sqrt()).min(long / w.max(h)).min(1.0)
    }
    /// The print in pixels.
    pub fn print(&self) -> (u32, u32) {
        let ((w, h), s) = (self.whole(), self.scale());
        // never past the bound because of rounding
        let q = |n: f32| if s == 1.0 { n as u32 } else { ((n * s).floor() as u32).max(16) };
        (q(w), q(h))
    }
    /// Samples a side for each pixel of the print, from one to two.
    pub fn side(&self) -> f32 {
        if self.quality != Quality::High {
            return 1.0;
        }
        let (w, h) = self.print();
        let (w, h) = (w as f32, h as f32);
        let long = LONGEST.min(self.longest as f32);
        let s = (MOST / (w * h)).sqrt().min(long / w.max(h)).min(2.0);
        if s < 1.2 { 1.0 } else { s } // less than that is not worth its price
    }
    pub fn samples(&self) -> (u32, u32) {
        let ((w, h), s) = (self.print(), self.side());
        ((w as f32 * s) as u32, (h as f32 * s) as u32)
    }
    /// How many samples there are in all, in millions.
    pub fn millions(&self) -> f32 {
        let (w, h) = self.samples();
        w as f32 * h as f32 / 1e6
    }
    /// Left, right, bottom and top of the window in the room.
    pub fn window(&self) -> [f32; 4] {
        window(self.size.0 as f32, self.size.1 as f32, self.lower)
    }
    /// The same with the margin.
    pub fn area(&self) -> [f32; 4] {
        let [l, r, b, t] = self.window();
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let (mx, my) = self.margins();
        let (ex, ey) = ((r - l) * mx as f32 / w, (t - b) * my as f32 / h);
        [l - ex, r + ex, b - ey, t + ey]
    }
    /// Print pixels for each pixel of the design, which has fifteen to the centimetre.
    pub fn design(&self) -> f32 {
        let [_, _, b, t] = self.window();
        self.size.1 as f32 * self.scale() / (t - b) / 15.0
    }
    /// Where the window lies in a print made for `other`: the corner, and the step from one pixel to the next.
    /// `glance` goes from -1 to 1 each way.
    pub fn in_print(&self, other: &Lay, glance: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let (mx, my) = self.margins();
        let at = [mx as f32 * glance[0], my as f32 * glance[1]];
        if self.size == other.size && self.lower == other.lower && self.margin == other.margin {
            let s = other.scale();
            return ([(mx as f32 + at[0]) * s, (my as f32 + at[1]) * s], [s; 2]);
        }
        // The camera stands still and its picture lies in one plane, so any other window is another piece of the same
        // picture: nothing moves while the new print is made, it is only less sharp.
        let ([l, r, b, t], [ol, or, ob, ot]) = (self.window(), other.area());
        let (pw, ph) = other.print();
        let k = [(r - l) / self.size.0 as f32, (t - b) / self.size.1 as f32]; // centimetres for each pixel
        let q = [pw as f32 / (or - ol), ph as f32 / (ot - ob)];
        ([(l - ol + at[0] * k[0]) * q[0], (ot - t + at[1] * k[1]) * q[1]], [k[0] * q[0], k[1] * q[1]])
    }
}
