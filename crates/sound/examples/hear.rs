//! Says some lines, writes them as WAV files, and draws what they sound like,
//! for someone who can only look: `cargo run -p interp_sound --example hear -- out`

use interp_sound::*;

fn wav(path: &str, x: &[f32]) {
    let mut b = Vec::with_capacity(44 + x.len() * 2);
    let n = (x.len() * 2) as u32;
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend((RATE as u32).to_le_bytes());
    b.extend((RATE as u32 * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for s in x {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}

/// Time across, 0 to 8000 Hz upwards, darker is louder.
fn picture(path: &str, x: &[f32], u: &Utterance) {
    let (hop, size, bins) = (RATE / 250, 1024usize, 340usize);
    let cols = x.len() / hop;
    let mut img = vec![255u8; cols * (bins + 40)];
    for c in 0..cols {
        for k in 0..bins {
            let f = k as f32 / bins as f32 * 8000.0;
            let w = std::f32::consts::TAU * f / RATE as f32;
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for i in (0..size).step_by(2) {
                let j = c * hop + i;
                if j >= x.len() {
                    break;
                }
                let h = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / size as f32).cos();
                // Lift the top end, as an ear does.
                let s = (x[j] - if j > 0 { x[j - 1] * 0.95 } else { 0.0 }) * h;
                re += s * (w * i as f32).cos();
                im += s * (w * i as f32).sin();
            }
            let db = 10.0 * (re * re + im * im + 1e-9).log10();
            img[(bins - 1 - k) * cols + c] = (255.0 - ((db + 32.0) / 48.0 * 255.0).clamp(0.0, 255.0)) as u8;
        }
        let m = u.mouth[(c * MOUTHS / 250).min(u.mouth.len() - 1)];
        for y in 0..(m.open * 36.0) as usize {
            img[(bins + 39 - y) * cols + c] = 90;
        }
    }
    let f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut e = png::Encoder::new(f, cols as u32, (bins + 40) as u32);
    e.set_color(png::ColorType::Grayscale);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&img).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("out".into());
    std::fs::create_dir_all(&dir).unwrap();
    let lines = [
        ("inspector", "Where were you when the bell went?", Tongue::Haskan, Voice::INSPECTOR, Manner::Plain),
        ("inspector_name", "He said Tevin. You did not.", Tongue::Haskan, Voice::INSPECTOR, Manner::Cold),
        (
            "prisoner",
            "I was mending a net, and the lamp was out. Tevin had the oil.",
            Tongue::Veluan,
            Voice::PRISONER,
            Manner::Plain,
        ),
        ("prisoner_weeping", "Tell her the boat was tied.", Tongue::Veluan, Voice::PRISONER, Manner::Weeping),
        ("you", "He says the boat was tied.", Tongue::Haskan, Voice::INTERPRETER, Manner::Plain),
    ];
    for (name, line, t, v, m) in lines {
        let u = say(line, t, &v, m, |w| w == "Tevin");
        let phones: Vec<String> = line
            .split_whitespace()
            .map(|w| {
                let w = w.trim_matches(|c: char| !c.is_alphanumeric());
                let w = if w == "Tevin" { t.name(w) } else { t.word(w) };
                w.syllables.iter().map(|s| s.sounds.join("")).collect::<Vec<_>>().join(".")
            })
            .collect();
        println!("{name}: {:.2} s  {}", u.seconds(), phones.join(" "));
        wav(&format!("{dir}/{name}.wav"), &u.samples);
        picture(&format!("{dir}/{name}.png"), &u.samples, &u);
    }
}
