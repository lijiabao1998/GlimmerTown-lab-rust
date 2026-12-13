//! Original synthesized cues and seasonal motifs. Keep the device alive only in
//! the desktop app. No media assets, network requests or changes to system volume.
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::f32::consts::TAU;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
#[derive(Default)]
struct Bus {
    signal: AtomicU64,
    frames: AtomicU32,
}
pub struct Audio {
    state: Arc<Bus>,
    _stream: Option<cpal::Stream>,
}
impl Audio {
    pub fn start(enabled: bool) -> Self {
        let state = Arc::new(Bus::default());
        let stream = enabled.then(|| open(state.clone())).flatten();
        if enabled && stream.is_none() {
            eprintln!("Audio unavailable. Playing silently.");
        }
        Self {
            state,
            _stream: stream,
        }
    }
    pub fn control(&self) -> Control {
        Control {
            state: self.state.clone(),
            half_second: AtomicU32::new(u32::MAX),
        }
    }
}
#[derive(bevy::prelude::Resource)]
pub struct Control {
    half_second: AtomicU32,
    state: Arc<Bus>,
}
impl Control {
    pub fn set(&self, g: &crate::game::Game) {
        let mode = if g.seq == 0 { 0 } else { g.prefs.sound };
        let t = &g.state.town;
        let season = crate::goals::season(t.day);
        let weather = t.weather;
        let light = if g.prefs.night {
            0.34 + 0.66 * ((g.state.hour / 24. - 0.25) * TAU).sin().max(0.).powf(0.7)
        } else {
            1.
        };
        let mark = (g.seconds * 2.) as u32;
        let ambience = if self.half_second.swap(mark, Ordering::Relaxed) != mark {
            let plants = t
                .occupied()
                .filter(|&i| t.cells[i].kind == crate::sim::Kind::Factory && t.cells[i].level > 0)
                .count();
            let greens = g.stats.coverage.values().filter(|&&m| m & 16 != 0).count();
            let nature = (greens as f32 / (t.n * t.n) as f32 / 0.06).min(1.)
                * ((light - 0.2) / 0.5).clamp(0., 1.)
                * if weather == 3 { 0.2 } else { 1. }
                * if season == 3 { 0.35 } else { 1. };
            let levels = [
                g.stats.traffic as f32 / 100.,
                g.stats.pop as f32 / 2600.,
                plants as f32 / 18.,
                nature,
            ];
            u32::from_le_bytes(levels.map(|l| (l.clamp(0., 1.) * 255.).round() as u8))
        } else {
            (self.state.signal.load(Ordering::Relaxed) >> 32) as u32
        };
        let msg = mode as u64
            | ((season as u64) << 2)
            | ((weather as u64) << 4)
            | ((g.cue as u64) << 8)
            | (u64::from(light < 0.5) << 11)
            | ((g.seq as u64) << 16)
            | ((ambience as u64) << 32);
        self.state.signal.store(msg, Ordering::Relaxed);
    }
}
fn open(state: Arc<Bus>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let stream = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, &config.config(), state),
        SampleFormat::I16 => stream::<i16>(&device, &config.config(), state),
        SampleFormat::U16 => stream::<u16>(&device, &config.config(), state),
        _ => None,
    }?;
    stream.play().ok()?;
    Some(stream)
}
fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    state: Arc<Bus>,
) -> Option<cpal::Stream> {
    let mut synth = Synth::default();
    let rate = config.sample_rate as f32;
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config,
            move |samples: &mut [T], _| {
                let control = state.signal.load(Ordering::Relaxed);
                state
                    .frames
                    .fetch_add((samples.len() / channels) as u32, Ordering::Relaxed);
                for frame in samples.chunks_mut(channels) {
                    frame.fill(T::from_sample(synth.generate(control, rate)));
                }
            },
            |e| eprintln!("Sound stream: {e}"),
            None,
        )
        .ok()
}

// The audio callback owns the oscillators. No allocation, file access,
// or simulation random numbers are involved in producing a frame.
#[derive(Default)]
struct Synth {
    age: f32,
    prev: u16,
    noise: u32,
    low: f32,
    wind: f32,
    clock: f64,
    beat: f32,
    motif: usize,
    lead: [Note; 4],
    pad: [Note; 2],
    volume: [f32; 4],
    slope: [f32; 4],
    remaining: u32,
    last: u32,
}
#[derive(Default, Clone, Copy)]
struct Note {
    pitch: f32,
    level: f32,
    age: f32,
    length: f32,
    triangle: bool,
}
fn tri(phase: f32) -> f32 {
    1. - 4. * (phase.fract() - 0.5).abs()
}
impl Note {
    fn next(&mut self, dt: f32) -> f32 {
        if self.age >= self.length {
            return 0.;
        }
        self.age += dt;
        if self.age < 0. {
            return 0.;
        }
        let x = self.age / self.length;
        let envelope = if x < 0.25 {
            x * 4.
        } else {
            (1. - (x - 0.25) / 0.75).powi(3)
        };
        let phase = self.pitch * self.age;
        let wave = if self.triangle {
            tri(phase)
        } else {
            (TAU * phase).sin()
        };
        wave * envelope * self.level
    }
}
fn fx(cue: u64, t: f32, low: f32) -> f32 {
    let square = |p: f32| if p.fract() < 0.5 { 1. } else { -1. };
    let gain = |at: f32, limit: f32, level: f32| {
        if (0.0..limit).contains(&at) {
            level * (0.001 / level).powf(at / limit)
        } else {
            0.
        }
    };
    match cue {
        1 => square(520. * t) * gain(t, 0.05, 0.05),
        2 => {
            square(t * (300. - 60. * t / 0.09)) * gain(t, 0.09, 0.07)
                + square(430. * (t - 0.06)) * gain(t - 0.06, 0.07, 0.05)
        }
        3 => ((110. * t).fract() * 2. - 1.) * gain(t, 0.18, 0.08),
        4 => [523., 659., 784., 1046.]
            .iter()
            .enumerate()
            .map(|(n, f)| {
                let at = t - 0.09 * n as f32;
                square(at * f) * gain(at, 0.14, 0.07)
            })
            .sum(),
        5 => tri(t * (760. + 70. * t / 0.06)) * gain(t, 0.06, 0.05),
        6 => low * gain(t, 0.5, 0.40),
        _ => 0.,
    }
}
impl Synth {
    fn strike(&mut self, season: usize, night: bool) {
        let root = [293.66, 329.63, 261.63, 220.][season];
        let intervals = match season {
            2 => [0, 2, 5, 7, 9, 12, 14],
            3 => [0, 3, 5, 7, 10, 12, 15],
            _ => [0, 2, 5, 7, 10, 12, 14],
        };
        let n = self.motif;
        let degree = [0, 3, 4, 2, 1, 3, 5, 6, 4, 2, 3, 1, 0, 2, 5, 3][n % 16];
        let pitch = root * 2f32.powf(intervals[degree] as f32 / 12.);
        let level = if night { 0.026 } else { 0.042 };
        self.lead[n % 3] = Note {
            pitch,
            level,
            age: 0.,
            length: if night { 1.5 } else { 1.1 },
            triangle: season < 2,
        };
        if n % 5 == 2 {
            self.lead[3] = Note {
                pitch: pitch * 2.,
                level: level * 0.5,
                age: -0.26,
                length: 0.7,
                triangle: false,
            };
        }
        if n.is_multiple_of(8) {
            self.pad = [0.5, 0.75].map(|ratio| Note {
                pitch: root * ratio,
                level: 0.012,
                age: 0.,
                length: 5.5,
                triangle: false,
            });
        }
        self.motif = n.wrapping_add(1);
    }
    fn generate(&mut self, control: u64, rate: f32) -> f32 {
        let dt = 1. / rate;
        let seq = (control >> 16) as u16;
        if self.prev != seq {
            self.prev = seq;
            self.age = 0.;
        }
        if control & 3 == 0 {
            self.age = 0.51;
            return 0.;
        }
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = self.noise as i32 as f32 / i32::MAX as f32;
        self.low += (white - self.low) * (TAU * 400. * dt).min(1.);
        self.wind += (self.low - self.wind) * (TAU * 125. * dt).min(1.);
        let mut out = if self.age < 0.5 {
            fx((control >> 8) & 7, self.age, self.low)
        } else {
            0.
        };
        self.age += dt;
        if control & 3 != 2 {
            return out;
        }
        let night = control & (1 << 11) != 0;
        let weather = (control >> 4) & 15;
        let period = if night { 0.90 } else { 0.62 };
        self.beat += dt;
        if self.beat >= period {
            self.beat -= period;
            self.strike(((control >> 2) & 3) as usize, night);
        }
        for note in self.lead.iter_mut().chain(&mut self.pad) {
            out += note.next(dt);
        }
        let levels = (control >> 32) as u32;
        if self.last != levels {
            self.last = levels;
            self.remaining = (rate * 1.3) as u32;
            for (i, v) in levels.to_le_bytes().into_iter().enumerate() {
                let goal = [0.05, 0.035, 0.045, 0.028][i] * v as f32 / 255.;
                self.slope[i] = (goal - self.volume[i]) / self.remaining as f32;
            }
        }
        if self.remaining > 0 {
            for (i, v) in self.volume.iter_mut().enumerate() {
                *v += self.slope[i];
            }
            self.remaining -= 1;
        }
        self.clock = (self.clock + f64::from(dt)) % 16.;
        let t = self.clock as f32;
        let w = t * TAU;
        let [road, talk, mill, birds] = self.volume;
        out += road * self.wind * (0.8 + 0.2 * (w * 0.5).sin());
        out += talk
            * 0.28
            * ((w * 185. + (w * 3.).sin() * 5.).sin() + self.low)
            * (w * 0.75).sin().powi(4);
        out += mill * (0.14 * (w * 55.).sin() + self.wind * 0.65);
        let chirp = t % 3.2;
        if chirp < 0.26 {
            out += birds
                * 0.55
                * (TAU * chirp * (1320. + 1130. * chirp)).sin()
                * (chirp * TAU / 0.52).sin().powi(2);
        }
        if matches!(weather, 1 | 3) {
            out += white * 0.006;
        }
        out.clamp(-0.9, 0.9)
    }
}

fn wave_file(name: &str, rate: u32, pcm: &[i16]) -> std::io::Result<()> {
    let len = pcm.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend((36 + len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend(len.to_le_bytes());
    for sample in pcm {
        b.extend(sample.to_le_bytes());
    }
    std::fs::write(name, b)
}
fn render(signal: u64, ms: u32, rate: u32) -> Vec<i16> {
    let mut synth = Synth::default();
    (0..rate * ms / 1000)
        .map(|_| (synth.generate(signal, rate as f32) * 32767.).round() as i16)
        .collect()
}
pub fn audit() -> std::io::Result<()> {
    std::fs::create_dir_all("target/aligned")?;
    // The stream stays muted throughout. The local WAV comes directly from the
    // same mixer, never from a microphone or a recording of the device.
    let output = Audio::start(true);
    let mut wav = Vec::new();
    let mut cues = Vec::new();
    let mut csv = String::from("clip,start_ms,length_ms,pcm_frames_24000,peak,rms,sign_changes\n");
    for (name, signal, ms) in [
        ("muted", 0x10100, 250),
        ("button", 0x10101, 200),
        ("build", 0x10201, 250),
        ("error", 0x10301, 320),
        ("celebrate", 0x10401, 550),
        ("growth", 0x10501, 180),
        ("storm", 0x10601, 620),
        ("spring", 0x10002, 3000),
        ("summer", 0x10006, 3000),
        ("autumn", 0x1000a, 3000),
        ("winter_night", 0x1080e, 3500),
        ("road", 0xff_00010002, 2500),
        ("crowd", 0xff00_00010002, 2500),
        ("industry", 0xff0000_00010002, 2500),
        ("nature", 0xff000000_00010002, 3900),
        ("city_rain", 0xbca0928c_00010012, 4000),
    ] {
        let samples = render(signal, ms, 24000);
        let peak = samples.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f64 / 32767.;
        let rms = (samples
            .iter()
            .map(|v| (*v as f64 / 32767.).powi(2))
            .sum::<f64>()
            / samples.len() as f64)
            .sqrt();
        let changes = samples
            .windows(2)
            .filter(|w| (w[0] < 0) != (w[1] < 0))
            .count();
        assert!(peak < 0.9 && (rms == 0.) == (name == "muted"));
        csv += &format!(
            "{name},{},{ms},{},{peak:.6},{rms:.6},{changes}\n",
            wav.len() / 24,
            samples.len()
        );
        if signal & 3 == 1 {
            cues.extend(render(signal, ms, 12000));
        }
        wav.extend(samples);
        for j in 0..240 {
            let k = wav.len() - j - 1;
            wav[k] = (wav[k] as i32 * j as i32 / 240) as i16;
        }
    }
    wave_file("target/aligned/sound-check.wav", 24000, &wav)?;
    wave_file("target/aligned/cues.wav", 12000, &cues)?;
    std::fs::write("target/aligned/audio.csv", csv)?;
    std::thread::sleep(std::time::Duration::from_millis(250));
    println!(
        "Audio check: 16 clips. Silent CPAL output frames = {}",
        output.state.frames.load(Ordering::Relaxed)
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn muted_is_silent_and_modes_are_bounded() {
        for mode in 0..3 {
            let samples = render(0xffffffff_00010130 + mode, 2000, 24000);
            assert_eq!(samples.iter().all(|x| *x == 0), mode == 0);
            assert!(samples.iter().all(|x| x.unsigned_abs() < 29000));
        }
    }
    #[test]
    fn silent_start_and_sequence_wrap() {
        let a = Audio::start(false);
        let control = a.control();
        let mut g = crate::game::Game::default();
        g.prefs.sound = 1;
        control.set(&g);
        assert_eq!(a.state.signal.load(Ordering::Relaxed) & 3, 0);
        g.seq = u16::MAX;
        g.apply(crate::game::Action::Sound);
        control.set(&g);
        assert_eq!(g.seq, 1);
        assert_eq!(a.state.signal.load(Ordering::Relaxed) & 3, 2);
        assert!(a._stream.is_none());
    }
    #[test]
    fn construction_chime_has_a_second_attack_and_no_tail() {
        let tone = render(0x10201, 300, 24000);
        assert!(tone[1445].abs() > tone[1300].abs() * 2);
        assert!(tone[3400..].iter().all(|&v| v == 0));
        assert_eq!(tone, render(0x10201, 300, 24000));
    }
    #[test]
    fn music_pulse_is_slower_at_night_and_layers_fade_in() {
        let first = |signal| {
            render(signal, 1100, 24000)
                .iter()
                .position(|x| *x != 0)
                .unwrap()
        };
        assert!((14870..14940).contains(&first(0x10002)));
        assert!((21590..21670).contains(&first(0x10802)));
        for offset in [32, 40, 48, 56] {
            let x = render(0x10002 | (255u64 << offset), 610, 24000);
            assert!(x.iter().any(|v| *v != 0));
        }
    }
}
