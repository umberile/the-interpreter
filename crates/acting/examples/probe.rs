use interp_sound::*;
fn main() {
    for (v, t, l) in [
        (Voice::INSPECTOR, Tongue::Haskan, "Where were you on Monday night?"),
        (Voice::PRISONER, Tongue::Veluan, "I was at the mill. Odile was there, and the wheel was turning."),
    ] {
        let u = say(l, t, &v, Manner::Plain, |_| false);
        let n = u.mouth.len();
        let w = MOUTHS / 12;
        let s: Vec<String> = u
            .mouth
            .chunks(w)
            .map(|c| {
                let a = c.iter().map(|m| m.open).fold(1.0, f32::min);
                let b = c.iter().map(|m| m.open).fold(0.0, f32::max);
                let r = c.iter().map(|m| m.round).sum::<f32>() / c.len() as f32;
                format!("{a:.2}-{b:.2}/{r:.1}")
            })
            .collect();
        println!("{n} {:.2}s {}", u.seconds(), s.join(" "));
    }
}
