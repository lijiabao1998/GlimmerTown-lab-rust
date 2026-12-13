//! Original synthesized cues and seasonal motifs. Keep the device alive only in
//! the desktop app. No media assets, network requests or changes to system volume.
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::f32::consts::TAU;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
pub struct Audio {
    state: Arc<AtomicU32>,
    _stream: Option<cpal::Stream>,
}
impl Audio {
    pub fn start(enabled: bool) -> Self {
        let state = Arc::new(AtomicU32::new(0));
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
        }
    }
}
#[derive(bevy::prelude::Resource)]
pub struct Control {
    state: Arc<AtomicU32>,
}
impl Control {
    pub fn set(&self, g: &crate::game::Game) {
        let mode = if g.seq == 0 { 0 } else { g.prefs.sound };
        let t = &g.state.town;
        let season = crate::goals::season(t.day);
        let weather = t.weather;
        let night = g.prefs.night && !(6.0..18.).contains(&g.state.hour);
        let cue = g.cue;
        let seq = g.seq;
        let ambience = u32::from(night)
            | (u32::from(g.stats.traffic >= 20) << 1)
            | (u32::from(g.stats.pop >= 60) << 2)
            | (u32::from(g.stats.pollution >= 10) << 3)
            | (u32::from(g.stats.coverage.values().any(|m| m & 16 != 0)) << 4);
        self.state.store(
            (mode as u32)
                | ((season as u32) << 2)
                | ((weather as u32) << 4)
                | ((cue as u32) << 8)
                | (ambience << 11)
                | ((seq as u32) << 16),
            Ordering::Relaxed,
        );
    }
}
fn open(state: Arc<AtomicU32>) -> Option<cpal::Stream> {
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
    state: Arc<AtomicU32>,
) -> Option<cpal::Stream> {
    let mut synth = Synth::default();
    let rate = config.sample_rate as f32;
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config,
            move |samples: &mut [T], _| {
                let control = state.load(Ordering::Relaxed);
                for frame in samples.chunks_mut(channels) {
                    frame.fill(T::from_sample(synth.generate(control, rate)));
                }
            },
            |e| eprintln!("Sound stream: {e}"),
            None,
        )
        .ok()
}
#[derive(Default)]
struct Synth {
    clock: f32,
    age: f32,
    prev: u16,
    noise: u32,
}
impl Synth {
    fn generate(&mut self, control: u32, rate: f32) -> f32 {
        let seq = (control >> 16) as u16;
        if self.prev != seq {
            self.prev = seq;
            self.age = 0.;
        }
        self.age += 1. / rate;
        self.clock = (self.clock + 1. / rate) % 16.;
        if control & 3 == 0 {
            return 0.;
        }
        let mut value = 0.;
        let cue = (control >> 8) & 7;
        if self.age < 0.35 && cue != 0 {
            let f = match cue {
                1 => 720.,
                2 => 355.,
                3 => 154.,
                _ => 880.,
            };
            value = (self.age * f * TAU).sin() * (-self.age * 16.).exp() * 0.065;
        }
        if control & 3 == 2 {
            let root = [261.63, 293.66, 220., 196.][((control >> 2) & 3) as usize];
            let settings = control >> 11;
            let night = settings & 1 != 0;
            let beat = self.clock * if night { 1. } else { 2. };
            let t = beat.fract() * 0.5;
            let f = root
                * [
                    1., 1.25, 1.5, 2., 1.875, 1.5, 1.25, 0.75, 1., 1.5, 1.25, 1.125, 1., 0.75, 1.,
                    1.5,
                ][beat as usize % 16];
            let volume = if night { 0.44 } else { 1. };
            let wave = TAU * self.clock;
            if settings & 2 != 0 {
                value += volume * 0.003 * (wave * 82. + (wave * 0.5).sin() * 22.).sin();
            }
            if settings & 4 != 0 {
                value += volume * 0.004 * (wave * root * 0.5).sin() * (wave * 0.25).sin().powi(4);
            }
            if settings & 8 != 0 {
                value += volume * 0.003 * (wave * 55.).sin();
            }
            if settings & 16 != 0 && !night && self.clock % 4. < 0.28 {
                let x = self.clock % 4.;
                value +=
                    0.005 * (TAU * x * (1350. + 650. * x)).sin() * (x * TAU / 0.56).sin().powi(2);
            }
            value +=
                volume * (TAU * f * t).sin() * 0.028 * (1. - t * 2.).powi(3) * (t * 120.).min(1.);
            if matches!((control >> 4) & 15, 1 | 3) {
                self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
                value += (self.noise as i32 as f32 / i32::MAX as f32) * 0.006;
            }
        }
        value
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn muted_is_silent_and_modes_are_bounded() {
        let mut s = Synth::default();
        for mode in 0..3 {
            let mut peak = 0f32;
            for _ in 0..24000 {
                let a = s.generate(mode + 0x10110 + (mode << 16), 48000.);
                peak = peak.max(a.abs());
            }
            assert_eq!(peak == 0., mode == 0);
            assert!(peak < 0.12);
        }
    }
}
