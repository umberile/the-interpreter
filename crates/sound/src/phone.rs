//! The sounds a mouth can make here, as targets for the synthesiser.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Vowel,
    /// l, r, j, w
    Glide,
    Nasal,
    Fricative,
    Stop,
    Tap,
    Pause,
}

/// Where the resonances of the throat and mouth go, and what drives them.
#[derive(Clone, Copy, Debug)]
pub struct Phone {
    pub key: &'static str,
    pub sort: Sort,
    /// Resonances in Hz, for a grown man.
    pub f: [f32; 4],
    /// How wide they are.
    pub b: [f32; 3],
    /// The voice, breath through the throat, and hiss at the teeth, 0 to 1.
    pub voice: f32,
    pub breath: f32,
    pub hiss: f32,
    /// Peaks of the hiss: frequency, width, strength.
    pub noise: [(f32, f32, f32); 2],
    /// How much goes through the nose.
    pub nose: f32,
    /// Milliseconds at an ordinary pace.
    pub ms: f32,
    /// How far the mouth is open, for the face.
    pub open: f32,
    /// How far the lips are pushed forward.
    pub round: f32,
}

const NONE: [(f32, f32, f32); 2] = [(3000.0, 1000.0, 0.0), (6000.0, 2000.0, 0.0)];

const fn vowel(key: &'static str, f: [f32; 4], ms: f32, open: f32, round: f32) -> Phone {
    Phone {
        key,
        sort: Sort::Vowel,
        f,
        b: [70.0, 95.0, 150.0],
        voice: 1.0,
        breath: 0.03,
        hiss: 0.0,
        noise: NONE,
        nose: 0.0,
        ms,
        open,
        round,
    }
}
const fn glide(key: &'static str, f: [f32; 4], ms: f32, open: f32, round: f32) -> Phone {
    Phone {
        key,
        sort: Sort::Glide,
        f,
        b: [80.0, 120.0, 200.0],
        voice: 0.62,
        breath: 0.03,
        hiss: 0.0,
        noise: NONE,
        nose: 0.0,
        ms,
        open,
        round,
    }
}
const fn nasal(key: &'static str, f: [f32; 4], ms: f32, open: f32) -> Phone {
    Phone {
        key,
        sort: Sort::Nasal,
        f,
        b: [90.0, 260.0, 320.0],
        voice: 0.55,
        breath: 0.0,
        hiss: 0.0,
        noise: NONE,
        nose: 1.0,
        ms,
        open,
        round: 0.0,
    }
}
const fn hiss(
    key: &'static str,
    f: [f32; 4],
    voice: f32,
    strength: f32,
    noise: [(f32, f32, f32); 2],
    ms: f32,
) -> Phone {
    Phone {
        key,
        sort: Sort::Fricative,
        f,
        b: [140.0, 160.0, 220.0],
        voice,
        breath: 0.05,
        hiss: strength,
        noise,
        nose: 0.0,
        ms,
        open: 0.12,
        round: 0.0,
    }
}
const fn stop(
    key: &'static str,
    f: [f32; 4],
    voice: f32,
    strength: f32,
    noise: [(f32, f32, f32); 2],
    ms: f32,
    open: f32,
) -> Phone {
    Phone {
        key,
        sort: Sort::Stop,
        f,
        b: [120.0, 140.0, 200.0],
        voice,
        breath: 0.0,
        hiss: strength,
        noise,
        nose: 0.0,
        ms,
        open,
        round: 0.0,
    }
}

pub const PHONES: &[Phone] = &[
    vowel("a", [740.0, 1250.0, 2550.0, 3500.0], 105.0, 1.0, 0.0),
    vowel("e", [520.0, 1820.0, 2560.0, 3500.0], 92.0, 0.55, 0.0),
    vowel("i", [300.0, 2230.0, 2980.0, 3600.0], 84.0, 0.28, 0.0),
    vowel("o", [500.0, 900.0, 2450.0, 3350.0], 98.0, 0.6, 0.75),
    vowel("u", [330.0, 820.0, 2300.0, 3300.0], 86.0, 0.3, 1.0),
    // Lax and central: the hurried vowels of Haskan.
    vowel("@", [500.0, 1420.0, 2480.0, 3450.0], 52.0, 0.35, 0.0),
    vowel("y", [310.0, 1720.0, 2250.0, 3300.0], 80.0, 0.28, 0.9),
    glide("l", [350.0, 1180.0, 2700.0, 3500.0], 62.0, 0.35, 0.0),
    glide("j", [290.0, 2150.0, 2900.0, 3600.0], 55.0, 0.25, 0.0),
    glide("w", [310.0, 720.0, 2250.0, 3300.0], 60.0, 0.2, 1.0),
    Phone {
        key: "r",
        sort: Sort::Tap,
        f: [420.0, 1380.0, 2050.0, 3300.0],
        b: [110.0, 160.0, 220.0],
        voice: 0.34,
        breath: 0.02,
        hiss: 0.0,
        noise: NONE,
        nose: 0.0,
        ms: 30.0,
        open: 0.35,
        round: 0.0,
    },
    nasal("m", [270.0, 1050.0, 2200.0, 3300.0], 68.0, 0.0),
    nasal("n", [280.0, 1480.0, 2500.0, 3400.0], 60.0, 0.2),
    hiss("s", [330.0, 1650.0, 2650.0, 3700.0], 0.0, 0.66, [(5000.0, 1200.0, 1.0), (7200.0, 1800.0, 0.8)], 98.0),
    hiss("S", [330.0, 1850.0, 2500.0, 3500.0], 0.0, 1.0, [(2700.0, 700.0, 1.0), (4600.0, 1500.0, 0.6)], 100.0),
    hiss("f", [330.0, 1100.0, 2300.0, 3400.0], 0.0, 0.3, [(1600.0, 1600.0, 0.35), (7200.0, 4000.0, 0.7)], 88.0),
    hiss("x", [420.0, 1500.0, 2400.0, 3400.0], 0.0, 0.8, [(1500.0, 420.0, 1.0), (3400.0, 1400.0, 0.3)], 88.0),
    hiss("v", [320.0, 1100.0, 2300.0, 3400.0], 0.55, 0.1, [(1600.0, 1600.0, 0.35), (6800.0, 4000.0, 0.6)], 62.0),
    hiss("z", [320.0, 1650.0, 2600.0, 3600.0], 0.5, 0.26, [(5000.0, 1300.0, 0.8), (7400.0, 1900.0, 0.8)], 74.0),
    Phone {
        key: "h",
        sort: Sort::Fricative,
        f: [500.0, 1500.0, 2500.0, 3500.0],
        b: [220.0, 180.0, 250.0],
        voice: 0.0,
        breath: 0.6,
        hiss: 0.0,
        noise: NONE,
        nose: 0.0,
        ms: 62.0,
        open: 0.5,
        round: 0.0,
    },
    stop("p", [250.0, 900.0, 2200.0, 3300.0], 0.0, 0.42, [(900.0, 700.0, 1.0), (2600.0, 2000.0, 0.35)], 92.0, 0.0),
    stop("t", [250.0, 1720.0, 2700.0, 3500.0], 0.0, 0.66, [(3900.0, 1300.0, 1.0), (6500.0, 2200.0, 0.7)], 88.0, 0.15),
    stop("k", [250.0, 1850.0, 2300.0, 3400.0], 0.0, 0.62, [(1900.0, 420.0, 1.0), (4200.0, 1500.0, 0.35)], 94.0, 0.2),
    stop("b", [250.0, 900.0, 2200.0, 3300.0], 0.34, 0.2, [(900.0, 700.0, 1.0), (2600.0, 2000.0, 0.3)], 66.0, 0.0),
    stop("d", [250.0, 1720.0, 2700.0, 3500.0], 0.34, 0.26, [(3800.0, 1300.0, 1.0), (6300.0, 2200.0, 0.5)], 62.0, 0.15),
    stop("g", [250.0, 1850.0, 2300.0, 3400.0], 0.34, 0.26, [(1900.0, 420.0, 1.0), (4000.0, 1500.0, 0.3)], 66.0, 0.2),
    Phone {
        key: "_",
        sort: Sort::Pause,
        f: [500.0, 1450.0, 2500.0, 3500.0],
        b: [100.0, 120.0, 200.0],
        voice: 0.0,
        breath: 0.0,
        hiss: 0.0,
        noise: NONE,
        nose: 0.0,
        ms: 120.0,
        open: 0.08,
        round: 0.0,
    },
];

pub fn phone(key: &str) -> &'static Phone {
    PHONES.iter().find(|p| p.key == key).unwrap_or(&PHONES[PHONES.len() - 1])
}
