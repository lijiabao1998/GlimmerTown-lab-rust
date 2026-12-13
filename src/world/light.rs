//! Time of day is a continuous solar phase; calendar dates only control
//! seasonal scenery. Highlights are composited after the dusk colour grade.
use super::*;
pub(super) struct Sky {
    pub(super) night: bool,
    pub(super) snow: bool,
    pub(super) season: u8,
    sun: f32,
    elevation: f32,
    dusk: f32,
    lean: i32,
    lamps: Vec<(i32, i32, i32)>,
    streets: Vec<(i32, i32, i32, bool)>,
    buoys: Vec<(i32, i32, i32)>,
}
// Alpha-weighted screen on an opaque sRGB target. The renderer records the
// near edge of each visible lot, so distant lamps cannot shine through it.
fn screen(dst: &mut u32, colour: u32, alpha: f32) {
    if alpha <= 0. {
        return;
    }
    let amount = (alpha.min(1.) * 255.).round() as u32;
    let component = |shift: u32| {
        let under = (*dst >> shift) & 255;
        let over = (colour >> shift) & 255;
        (under + ((255 - under) * over * amount + 32512) / 65025) << shift
    };
    *dst = component(16) | component(8) | component(0);
}
impl Sky {
    pub(super) fn new(s: &Scene) -> Self {
        let day = s.town.day.saturating_sub(1) % 360 + 1;
        let season = ((day - 1) / 100) as u8;
        let phase = s.hour.rem_euclid(24.) / 24.;
        let elevation = ((phase - 0.25) * std::f32::consts::TAU).sin();
        let sun = 0.34 + 0.66 * elevation.max(0.).powf(0.7);
        let dusk = if elevation > 0. {
            1. - elevation / 0.30
        } else {
            1. + elevation / 0.25
        };
        Self {
            night: sun < 0.72 || s.town.weather == 3,
            snow: s.town.weather == 2 || season == 3,
            season,
            sun,
            elevation,
            dusk: dusk.max(0.),
            lean: if phase <= 0.5 { 1 } else { -1 },
            lamps: Vec::new(),
            streets: Vec::new(),
            buoys: Vec::new(),
        }
    }
    pub(super) fn night_depth(&self) -> f32 {
        ((0.72 - self.sun) / 0.38).clamp(0., 1.)
    }
    pub(super) fn buoy(&mut self, x: i32, y: i32, z: f32) {
        self.buoys.push((x, y, scaled(30, z)));
    }
    pub(super) fn clear(&self, p: &mut Canvas) {
        for y in 0..p.h {
            let a = (y * 255 / p.h) as u32;
            let sea = mix(0x407fbf, 0x3770b7, a);
            p.rect(
                0,
                y,
                p.w,
                1,
                if y % 15 == 0 {
                    mix(sea, 0x8ec5da, 36)
                } else {
                    sea
                },
            );
        }
    }
    pub(super) fn shadow(&self, p: &mut Canvas, x: i32, y: i32, size: i32, c: Cell, z: f32) {
        let width = if c.kind == Tree { 8 } else { 21 * size };
        let r = scaled(width, z);
        let length = scaled(
            if c.kind == Tree {
                8
            } else {
                7 * size + i32::from(c.level) * 3
            },
            z,
        );
        let dx = length * self.lean;
        let dy = length / 3;
        let alpha = (33. + self.elevation.max(0.) * 28.) as u32;
        for v in -r / 2..=r / 2 {
            let span = r - 2 * v.abs();
            let cy = y + v + dy;
            if !(0..p.h).contains(&cy) {
                continue;
            }
            for u in (x - span + dx).max(0)..=(x + span + dx).min(p.w - 1) {
                blend(p, u, cy, 0x101c32, alpha);
            }
        }
    }
    pub(super) fn street_light(&mut self, x: i32, y: i32, r: i32, warm: bool) {
        if self.night && r > 1 {
            self.streets.push((x, y, r, warm));
        }
    }
    pub(super) fn lamp(&mut self, x: i32, y: i32, r: i32) {
        if self.night && r > 1 {
            self.lamps.push((x, y, r));
        }
    }
    pub(super) fn smoke(&self, s: &Scene, p: &mut Canvas, x: i32, y: i32) {
        let z = s.view.zoom;
        for j in 0..5 {
            let n = (s.time % 45 + j * 9) % 45;
            let u = x + scaled((n / 5) as i32, z);
            let v = y - scaled((22 + n) as i32, z);
            let r = scaled((2 + n / 9) as i32, z);
            p.ellipse(u, v, r, r, mix(0x413530, 0xb6b4b4, n * 4));
        }
        p.ellipse(x, y - scaled(18, z), scaled(5, z), scaled(8, z), 0xb33221);
        p.ellipse(
            x,
            y - scaled(17, z),
            scaled(3, z),
            scaled(4 + (s.time % 3) as i32, z),
            0xfcb344,
        );
    }
    pub(super) fn finish(&self, s: &Scene, p: &mut Canvas, occlusion: &[i32]) {
        let weather = s.town.weather;
        let ambient = match weather {
            1 => 0.90,
            3 => 0.76,
            _ => 1.,
        };
        // T619 midnight primaries. T149 distinguishes cool dawn from sunset.
        let to_day = ((self.sun - 0.34) / 0.66).clamp(0., 1.);
        let (twilight, colour) = if self.lean > 0 {
            (self.dusk * 0.14, [80., 140., 255.])
        } else {
            (self.dusk * 0.16, [255., 145., 60.])
        };
        let shade = |channel: f32| (channel + (255. - channel) * to_day) * (1. - twilight) / 255.;
        let flash = if weather == 3 && s.time % 87 <= 1 {
            58
        } else {
            0
        };
        let table = |factor: f32, offset: f32, shift: u32| -> [u32; 256] {
            std::array::from_fn(|i| {
                let a = (i as f32 * factor * ambient + offset).round() as u32 + flash;
                a.min(255) << shift
            })
        };
        let r = table(
            shade(96.),
            twilight * colour[0] + if weather == 4 { 9. } else { 0. },
            16,
        );
        let g = table(shade(108.), twilight * colour[1], 8);
        let b = table(shade(172.), twilight * colour[2], 0);
        if self.sun < 0.999 || weather != 0 {
            for c in &mut p.rgb {
                if *c == 0xffdc83 {
                    *c = mix(0xb29876, *c, (to_day * 255.) as u32);
                    continue;
                }
                if matches!(*c, 0xffb865 | 0xffd693 | 0x78d5da | 0xc96091 | 0x9483ce) {
                    continue;
                }
                *c = r[(*c >> 16 & 255) as usize]
                    | g[(*c >> 8 & 255) as usize]
                    | b[(*c & 255) as usize];
            }
        }
        // Composite the static street lamp after the dusk pass. A tapered
        // shaft reaches the road beneath a broad, soft falloff at the bulb.
        let depth = self.night_depth();
        let strength = ((0.72 - self.sun) / 0.5).clamp(0., 1.);
        for &(x, y, r) in &self.buoys {
            for v in (-r).max(-y)..=r.min(p.h - 1 - y) {
                for u in (-r).max(-x)..=r.min(p.w - 1 - x) {
                    let index = ((y + v) * p.w + x + u) as usize;
                    if occlusion.get(index).is_some_and(|&d| d > y) {
                        continue;
                    }
                    let distance = ((u * u + v * v) as f32).sqrt() / r as f32;
                    if distance < 1. {
                        let lamp = u.abs() * 30 <= r && (v * 5 + r).abs() * 6 <= r;
                        screen(
                            &mut p.rgb[index],
                            0xffdc8c,
                            if lamp {
                                strength
                            } else {
                                0.22 * depth * (1. - distance)
                            },
                        );
                    }
                }
            }
        }
        for &(x, y, r, warm) in &self.streets {
            if x < -r || x >= p.w + r || y < -2 * r || y >= p.h + r {
                continue;
            }
            let light = if warm { 0xffc873 } else { 0xbbdfff };
            let foot = y + scaled(27, s.view.zoom);
            for v in (-r).max(-y)..=(r * 2).min(p.h - 1 - y) {
                let h = v as f32 / r as f32;
                let width = (0.0625 + 0.32 * h).max(0.01);
                for u in (-r).max(-x)..=r.min(p.w - 1 - x) {
                    let index = ((y + v) * p.w + x + u) as usize;
                    if occlusion.get(index).is_some_and(|&d| d > foot) {
                        continue;
                    }
                    let w = u as f32 / r as f32;
                    let distance = (w * w + h * h).sqrt();
                    if distance < 1. {
                        let falloff = 0.64 * (1. - distance) + 0.21 * (1. - 2. * distance).max(0.);
                        screen(&mut p.rgb[index], 0xffca72, strength * falloff);
                    }
                    if h >= 0. {
                        let beam = (1. - w.abs() / width).max(0.) * (1. - h * 24. / 34.).max(0.);
                        let dy = h - 1.5;
                        let pool = if w * w * 4.76 + dy * dy * 36. <= 1. {
                            (1. - 2.4 * (w * w + dy * dy).sqrt()).max(0.)
                        } else {
                            0.
                        };
                        screen(
                            &mut p.rgb[index],
                            light,
                            strength * (beam * 0.5 + pool * 0.55),
                        );
                    }
                }
            }
        }
        for &(x, y, r) in &self.lamps {
            if x < -r || x >= p.w + r || y < -r || y >= p.h + r {
                continue;
            }
            let rr = r * r;
            for v in (-r).max(-y)..=r.min(p.h - 1 - y) {
                for u in (-r).max(-x)..=r.min(p.w - 1 - x) {
                    let d = u * u + v * v;
                    if d >= rr {
                        continue;
                    }
                    let f = 1. - (d as f32 / rr as f32).sqrt();
                    blend(p, x + u, y + v, 0xffdea4, (f * f * 157.) as u32);
                }
            }
        }
        let count = match weather {
            1 => 325,
            2 => 204,
            3 => 590,
            _ => 0,
        };
        for k in 0..count {
            let seed = hash(k + 825);
            let speed = if weather == 2 {
                2 + seed % 4
            } else {
                19 + seed % 21
            };
            let tick = s.time.wrapping_mul(speed);
            let v = seed.wrapping_add(tick) % p.h as u32;
            let u = (seed >> 12).wrapping_add(tick / 4) % p.w as u32;
            let (x, y) = (u as i32, v as i32);
            if weather == 2 {
                let sway = (s.time as f32 * 0.11 + k as f32).cos();
                p.rect(x + (sway * 9.) as i32, y, 2, 2, 0xdbeaf0);
            } else {
                for j in 0..8 {
                    blend(p, x + j / 4, y + j, 0xb3d7f2, 46 + (j * 7) as u32);
                }
            }
        }
    }
    pub(super) fn leaves(&self, s: &Scene, p: &mut Canvas, x: i32, y: i32, seed: u32) {
        if !matches!(self.season, 0 | 2) || self.snow || seed % 7 > 1 || s.view.zoom < 0.7 {
            return;
        }
        let z = s.view.zoom;
        let phase = ((s.time / 2 + seed % 37) % 37) as i32;
        let swing = (phase as f32 * 0.26).sin();
        let u = x + scaled((swing * 8.) as i32 + phase / 3, z);
        let v = y + scaled(phase - 34, z);
        p.rect(
            u,
            v,
            scaled(2, z),
            scaled(1, z),
            if self.season == 0 { 0xf7bdca } else { 0xf5aa45 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daylight_calendar_and_twilight_are_independent() {
        let mut town = Town::blank();
        let stats = town.stats();
        for (day, season) in [
            (1, 0),
            (100, 0),
            (101, 1),
            (200, 1),
            (201, 2),
            (300, 2),
            (301, 3),
            (360, 3),
            (361, 0),
        ] {
            town.day = day;
            let sky = |hour| {
                Sky::new(&Scene {
                    town: &town,
                    stats: &stats,
                    view: View::default(),
                    hover: None,
                    tool: None,
                    time: 0,
                    hour,
                    layer: 0,
                    alerts: false,
                    life: None,
                })
            };
            assert_eq!(sky(12.).season, season);
            assert_eq!(sky(12.).snow, season == 3);
            assert!(sky(0.).night);
            assert!(!sky(12.).night);
            assert!((sky(6.).dusk - 1.).abs() < 0.001);
            assert!((sky(18.).dusk - 1.).abs() < 0.001);
            assert!(sky(5.9).dusk > 0.8 && sky(18.1).dusk > 0.8);
        }
    }
}
