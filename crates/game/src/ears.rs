//! The loudspeakers. Everything still works when there are none.

use crate::voices::Cue;
use interp_sound::{Mixer, RATE, noise};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

pub struct Ears {
    mixer: Arc<Mutex<Mixer>>,
    /// Dropped with this, which ends the thread that holds the device.
    _alive: Sender<Wake>,
    state: Arc<Mutex<String>>,
}

enum Wake {
    /// The device went away or changed: headphones pulled out, for one.
    Lost,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Ears {
    /// Starts at once and finds the device in its own time.
    pub fn open(volume: f32) -> Ears {
        let mixer = Arc::new(Mutex::new(Mixer::new(volume)));
        let state = Arc::new(Mutex::new("no sound yet".to_string()));
        let (tx, rx) = channel();
        let (m, s, back) = (mixer.clone(), state.clone(), tx.clone());
        // The device lives on its own thread: Windows wants its sound and its
        // windows set up in different ways, and this one may wait for a driver.
        std::thread::Builder::new().name("ears".into()).spawn(move || hold(m, s, back, rx)).ok();
        Ears { mixer, _alive: tx, state }
    }

    pub fn volume(&self, v: f32) {
        lock(&self.mixer).volume = v;
    }

    /// What it is playing through, or why it is not.
    pub fn state(&self) -> String {
        lock(&self.state).clone()
    }

    pub fn hear(&self, cues: Vec<Cue>) {
        if cues.is_empty() {
            return;
        }
        // Everything slow is done before the lock.
        let ready: Vec<(Cue, Vec<f32>)> = cues
            .into_iter()
            .map(|c| {
                let x = if let Cue::Noise { which, take, .. } = &c { noise(*which, *take) } else { vec![] };
                (c, x)
            })
            .collect();
        let mut m = lock(&self.mixer);
        for (c, made) in ready {
            match c {
                Cue::Speak { samples, pan, loud } => m.speak(samples, pan, loud),
                Cue::Noise { pan, .. } => m.play(made, pan, 1.0),
                Cue::Tape(on) => m.air.tape = on,
                Cue::Hush => m.hush(),
            }
        }
    }
}

fn hold(mixer: Arc<Mutex<Mixer>>, state: Arc<Mutex<String>>, tell: Sender<Wake>, rx: Receiver<Wake>) {
    // The only senders left are ours and the stream's once the game lets go, so
    // the thread is ended by watching how many hold on to the mixer instead.
    let mut stream = None;
    loop {
        if stream.is_none() {
            match start(&mixer, tell.clone()) {
                Ok((s, name)) => {
                    *lock(&state) = name;
                    stream = Some(s);
                }
                Err(e) => *lock(&state) = format!("no sound: {e}"),
            }
        }
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Wake::Lost) => {
                stream = None;
                std::thread::sleep(Duration::from_millis(300));
                while rx.try_recv().is_ok() {}
            }
            Err(_) => {
                if Arc::strong_count(&state) == 1 {
                    return;
                }
            }
        }
    }
}

fn start(mixer: &Arc<Mutex<Mixer>>, tell: Sender<Wake>) -> Result<(Stream, String), String> {
    let device = cpal::default_host().default_output_device().ok_or("there is no loudspeaker")?;
    let best = device.default_output_config().map_err(|e| e.to_string())?;
    let (format, config): (SampleFormat, StreamConfig) = (best.sample_format(), best.into());
    let stream = match format {
        SampleFormat::F32 => run::<f32>(&device, config, mixer, tell),
        SampleFormat::I16 => run::<i16>(&device, config, mixer, tell),
        SampleFormat::U16 => run::<u16>(&device, config, mixer, tell),
        SampleFormat::I32 => run::<i32>(&device, config, mixer, tell),
        SampleFormat::U8 => run::<u8>(&device, config, mixer, tell),
        SampleFormat::F64 => run::<f64>(&device, config, mixer, tell),
        other => Err(format!("the loudspeaker wants {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, format!("{} channels at {} Hz, {format}", config.channels, config.sample_rate)))
}

/// Walks along the mixer's 48 000 steps a second at whatever pace the device keeps.
struct Steps {
    pace: f32,
    at: f32,
    a: (f32, f32),
    b: (f32, f32),
}

impl Steps {
    fn next(&mut self, m: &mut Mixer) -> (f32, f32) {
        self.at += self.pace;
        while self.at >= 1.0 {
            self.at -= 1.0;
            self.a = self.b;
            self.b = m.next();
        }
        let mix = |a: f32, b: f32| a + (b - a) * self.at;
        (mix(self.a.0, self.b.0), mix(self.a.1, self.b.1))
    }
}

fn run<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mixer: &Arc<Mutex<Mixer>>,
    tell: Sender<Wake>,
) -> Result<Stream, String> {
    let mixer = mixer.clone();
    let channels = config.channels as usize;
    let mut steps = Steps { pace: RATE as f32 / config.sample_rate as f32, at: 0.0, a: (0.0, 0.0), b: (0.0, 0.0) };
    let fill = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        let mut m = lock(&mixer);
        // How long it takes from here to the ear. Some drivers have no idea.
        let t = info.timestamp();
        let late = t.playback.duration_since(t.callback).as_secs_f32().min(0.5);
        m.report(late);
        for frame in out.chunks_mut(channels) {
            let (l, r) = steps.next(&mut m);
            for (k, x) in frame.iter_mut().enumerate() {
                *x = T::from_sample(match (channels, k) {
                    (1, _) => (l + r) * 0.5,
                    (_, 0) => l,
                    (_, 1) => r,
                    _ => 0.0,
                });
            }
        }
    };
    use cpal::ErrorKind as E;
    let trouble = move |e: cpal::Error| match e.kind() {
        // A stutter, or Windows being stingy with priority. Nothing to do about either.
        E::Xrun | E::RealtimeDenied => {}
        _ => {
            let _ = tell.send(Wake::Lost);
        }
    };
    device.build_output_stream(config, fill, trouble, Some(Duration::from_secs(5))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_pace_keeps_the_pitch() {
        // A tone through a slower device: count how often it crosses zero.
        for rate in [44_100, 48_000, 96_000, 22_050] {
            let mut m = Mixer::new(1.0);
            let tone = (0..RATE * 2).map(|i| (i as f32 * std::f32::consts::TAU * 440.0 / RATE as f32).sin() * 0.5);
            m.play(tone.collect::<Vec<_>>(), -1.0, 1.0);
            let mut s = Steps { pace: RATE as f32 / rate as f32, at: 0.0, a: (0.0, 0.0), b: (0.0, 0.0) };
            let x: Vec<f32> = (0..rate).map(|_| s.next(&mut m).0).collect();
            let up = x[rate / 2..].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
            assert!((218..=222).contains(&up), "{rate}: {up}");
        }
    }
}
