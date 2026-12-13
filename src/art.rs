//! Procedural 2:1 town sprites. One tile spans 64 x 32 screen pixels.
//! Local coordinates run from -16 to 16 on each map axis per tile.
//! Only the camera rotates. Roof ridges, entrances and wings remain in town space.
use crate::{
    canvas::{Canvas, mix},
    catalog::{self, Class},
    sim::Kind,
};
mod blocks;
pub use blocks::block;
mod civic;
mod facades;
mod gardens;
mod highrise;
pub use highrise::tower;
mod sites;
mod zones;
use facades::{Finish::*, Roof::*};

const INK: u32 = 0x263141;
const LIGHT: u32 = 0xffdc83;
const IVORY: u32 = 0xffefcb;
const SNOW: u32 = 0xe4eff1;

#[allow(clippy::too_many_arguments)]
pub fn building(
    p: &mut Canvas,
    x: i32,
    y: i32,
    kind: Kind,
    level: u8,
    seed: u32,
    t: u32,
    night: bool,
) {
    // The tool ribbon has room for a single building, not a full campus.
    let mut s = Plot {
        p,
        x,
        y,
        seed,
        t,
        night,
        turn: 0,
        season: 1,
        snow: false,
    };
    match kind {
        Kind::Project(i) => s.project(i, 1),
        _ => s.render(kind, level),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    p: &mut Canvas,
    x: i32,
    y: i32,
    kind: Kind,
    level: u8,
    seed: u32,
    t: u32,
    night: bool,
    day: u32,
    rotation: u8,
    building: bool,
    snow: bool,
) {
    let mut s = Plot {
        p,
        x,
        y,
        seed,
        t,
        night,
        turn: rotation & 3,
        season: ((day.saturating_sub(1) % 360) / 100) as u8,
        snow,
    };
    let size = match kind {
        Kind::Project(i) => catalog::get(i).size.clamp(1, 6) as i32,
        _ => 1,
    };
    if building {
        s.site(size);
    } else if let Kind::Project(i) = kind {
        s.project(i, size);
    } else {
        s.render(kind, level);
    }
}

struct Plot<'a> {
    p: &'a mut Canvas,
    x: i32,
    y: i32,
    seed: u32,
    t: u32,
    night: bool,
    turn: u8,
    season: u8,
    snow: bool,
}

impl Plot<'_> {
    fn point(&self, a: i32, b: i32, h: i32) -> (i32, i32) {
        let (u, v) = match self.turn {
            0 => (a, b),
            1 => (-b, a),
            2 => (-a, -b),
            _ => (b, -a),
        };
        (self.x + u - v, self.y + (u + v).div_euclid(2) - h)
    }

    fn at(&mut self, a: i32, b: i32, h: i32) -> Plot<'_> {
        let (x, y) = self.point(a, b, h);
        Plot {
            p: &mut *self.p,
            x,
            y,
            ..*self
        }
    }

    fn diamond(&mut self, r: i32, color: u32) {
        let (x, y) = (self.x, self.y);
        self.p.poly(
            &[(x - 2 * r, y), (x, y - r), (x + 2 * r, y), (x, y + r)],
            color,
        );
    }

    fn light(&self) -> u32 {
        if self.night { LIGHT } else { IVORY }
    }

    fn render(&mut self, k: Kind, l: u8) {
        let n = i32::from(l.min(6));
        let variant = self.seed.rotate_left(13).wrapping_mul(0x52dce729);
        match k {
            Kind::Tree => self.tree(11 + ((variant >> 9) % 5) as i32),
            Kind::Park => self.garden(1, "park"),
            Kind::Power => self.industrial(1, "plant"),
            Kind::Tower => self.water_tower(),
            Kind::Home if n > 0 => self.residence(n, variant),
            Kind::Shop if n > 0 => self.commercial(n, variant),
            Kind::Factory if n > 0 => self.workshop(n, variant),
            Kind::Office if n > 0 => {
                let wall = match variant % 3 {
                    0 => Glass,
                    1 => Steel,
                    _ => Blue,
                };
                let h = n * 16 + 6 + if n == 3 { (variant % 6) as i32 * 8 } else { 0 };
                self.house(12, 12, h, wall, Flat);
                if variant & 1 == 1 {
                    self.at(-3, 0, h).house(7, 9, 18, wall, Flat);
                } else {
                    self.at(-4, -4, h).mast(11);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_weather_night_and_construction_are_visible() {
        let sample = |kind, turn, night, building, snow| {
            let mut p = Canvas::new(148, 190);
            draw(
                &mut p, 74, 150, kind, 2, 711, 0, night, 156, turn, building, snow,
            );
            p.rgb
        };
        let reference = sample(Kind::Home, 0, false, false, false);
        assert_ne!(reference, sample(Kind::Home, 0, true, false, false));
        assert_ne!(reference, sample(Kind::Home, 0, false, true, false));
        assert_ne!(reference, sample(Kind::Home, 0, false, false, true));
        assert_ne!(reference, sample(Kind::Home, 1, false, false, false));
        assert!(sample(Kind::Office, 1, true, false, false).contains(&LIGHT));
    }

    #[test]
    fn commercial_growth_changes_the_skyline() {
        let mut p = Canvas::new(88, 220);
        let mut highest = [i32::MAX; 3];
        for level in 1..=3 {
            for seed in 11..43 {
                p.rgb.fill(0);
                draw(
                    &mut p,
                    44,
                    190,
                    Kind::Shop,
                    level,
                    seed,
                    0,
                    false,
                    150,
                    0,
                    false,
                    false,
                );
                let top = p
                    .rgb
                    .chunks_exact(p.w as usize)
                    .position(|row| row.iter().any(|&c| c != 0))
                    .unwrap() as i32;
                let slot = &mut highest[level as usize - 1];
                *slot = (*slot).min(top);
            }
        }
        assert!(highest[2] < highest[1] && highest[1] < highest[0]);
    }

    #[test]
    fn seasons_and_wind_change_foliage_and_the_rotor() {
        let render = |kind, t, day| {
            let mut p = Canvas::new(156, 180);
            draw(&mut p, 78, 130, kind, 0, 17, t, false, day, 0, false, false);
            p.rgb
        };
        let wind = Kind::Project(catalog::find("wind").unwrap());
        assert!(render(wind, 0, 90) != render(wind, 9, 90));
        assert!(render(Kind::Tree, 0, 90) != render(Kind::Tree, 0, 234));
        assert!(render(Kind::Tree, 0, 320) == render(Kind::Tree, 5, 320));
    }

    #[test]
    fn every_non_road_project_renders_in_every_orientation() {
        let mut p = Canvas::new(420, 330);
        for (id, e) in catalog::ITEMS.iter().enumerate() {
            if e.cat == "road" && e.size == 1 {
                continue;
            }
            for turn in 0..4 {
                p.rgb.fill(0);
                draw(
                    &mut p,
                    210,
                    220,
                    Kind::Project(id as u16),
                    0,
                    1234,
                    233,
                    turn % 2 == 0,
                    15 + u32::from(turn) * 100,
                    turn,
                    false,
                    turn == 3,
                );
                assert!(
                    p.rgb.iter().any(|c| *c != 0),
                    "missing {} at angle {turn}",
                    e.id
                );
            }
        }
    }
}
