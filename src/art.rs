//! Original, procedurally drawn town sprites. A plot is 48 by 24 pixels.
//! Every face uses the same 2:1 slope as the roads. Its origin is ground level.

use crate::{canvas::Canvas, sim::Kind};

const INK: u32 = 0x273f55;
const LIGHT: u32 = 0xffdc83;
const IVORY: u32 = 0xffefca;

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
    let mut plot = Plot {
        p,
        x,
        y,
        seed,
        t,
        night,
    };
    let floors = i32::from(level.min(3));
    match kind {
        Kind::Tree => {
            if seed & 3 == 0 {
                plot.tree(-7, -1, 5);
                plot.tree(5, 2, 7);
            } else {
                plot.tree(0, 1, 6 + (seed % 3) as i32);
            }
        }
        Kind::Park => plot.park(),
        Kind::Tower => plot.tower(),
        Kind::Power => plot.works(2, true),
        Kind::Home if floors > 0 => plot.home(floors),
        Kind::Shop if floors > 0 => plot.shop(floors),
        Kind::Factory if floors > 0 => plot.works(floors, false),
        _ => {}
    }
}

struct Plot<'a> {
    p: &'a mut Canvas,
    x: i32,
    y: i32,
    seed: u32,
    t: u32,
    night: bool,
}

impl Plot<'_> {
    fn lamp(&self, index: i32) -> u32 {
        if self.night {
            if (self.seed ^ index as u32) & 3 == 1 {
                0x426077
            } else {
                LIGHT
            }
        } else {
            0x77c2d0
        }
    }

    fn tree(&mut self, dx: i32, dy: i32, r: i32) {
        let (x, y) = (self.x + dx, self.y + dy);
        let p = &mut self.p;
        p.ellipse(x + 1, y, r - 1, 2, 0x4d8161);
        p.rect(x - 1, y - 9, 3, 10, 0x62483d);
        p.line(x - 1, y - 6, x - 1, y - 1, 0xc68854);
        let style = self.seed.wrapping_add(dx as u32);
        if style & 3 == 1 {
            // A layered fir, with a sunlit left edge on each tier.
            for k in 0..3 {
                let w = r - k;
                let bottom = y - 4 - k * 4;
                let top = bottom - w - 4;
                p.poly(
                    &[
                        (x - w, bottom - 1),
                        (x, top),
                        (x + w, bottom - 1),
                        (x, bottom + 1),
                    ],
                    0x24595b,
                );
                p.poly(&[(x - w, bottom - 2), (x, top), (x + 1, bottom)], 0x4c956b);
                p.line(x - w + 1, bottom - 3, x, top, 0x8dbc72);
            }
            return;
        }
        let (shade, mid, sun, rim) = match style % 5 {
            0 => (0x724a48, 0xc96845, 0xe99055, 0xffcc69),
            2 => (0x2e6056, 0x418671, 0x6eb974, 0x9bdc80),
            _ => (0x365e4b, 0x619950, 0x96c45b, 0xc3e87d),
        };
        let top = y - r - 5;
        p.ellipse(x, top, r, r + 1, shade);
        p.ellipse(x - 1, top - 2, r - 1, r, mid);
        p.ellipse(x - 3, top, r - 2, r - 2, mid);
        p.ellipse(x - 2, top - 4, r - 2, r - 3, sun);
        p.ellipse(x + 2, top - 2, 2, 2, sun);
        p.line(x - 3, top - 5, x - 1, top - 6, rim);
        p.pixel(x - 4, top - 2, rim);
        p.pixel(x + 3, top + 1, mid);
    }

    fn park(&mut self) {
        self.tree(-9, -1, 5);
        self.tree(8, -3, 5);
        let (x, y) = (self.x, self.y + 4);
        let p = &mut self.p;
        // A stone drinking fountain with two animated jets.
        p.ellipse(x, y, 7, 3, 0x56787c);
        p.ellipse(x, y - 2, 7, 3, IVORY);
        p.ellipse(x, y - 2, 5, 2, 0x4ab7c9);
        p.rect(x - 1, y - 6, 3, 5, 0xb8c8bb);
        p.line(x, y - 6, x, y - 9, 0x98edf2);
        for dir in [-1, 1] {
            let offset = (self.t / 2 % 3) as i32;
            p.line(x, y - 8, x + 2 * dir, y - 7, 0xe2fffc);
            p.pixel(x + 3 * dir, y - 6 + offset, IVORY);
        }
        p.rect(x + 10, y - 9, 1, 10, INK);
        p.rect(x + 9, y - 10, 3, 4, INK);
        p.rect(x + 9, y - 9, 3, 2, if self.night { LIGHT } else { IVORY });
    }

    // Return the roof's central y coordinate. The left wall catches sunlight.
    fn block(&mut self, w: i32, h: i32, lit: u32, shade: u32, roof: u32) -> i32 {
        let (x, y) = (self.x, self.y);
        let p = &mut self.p;
        let d = w / 2;
        let z = y - h;
        for (side, color) in [(-1, lit), (1, shade)] {
            let end = x + side * w;
            p.poly(&[(end, y), (x, y + d), (x, z + d), (end, z)], color);
            p.line(end, y, x, y + d, INK);
            p.line(end, z, end, y, INK);
            p.line(end, z + 1, x, z + d + 1, 0x6f6965);
        }
        p.line(x, y + d - 1, x, z + d + 1, IVORY);
        p.poly(&[(x - w, z), (x, z - d), (x + w, z), (x, z + d)], roof);
        for side in [-1, 1] {
            p.line(x, z - d, x + side * w, z, INK);
            p.line(x + side * w, z, x, z + d, IVORY);
        }
        z
    }

    fn windows(&mut self, w: i32, floors: i32, first: i32) {
        for f in first..floors {
            for side in [-1, 1] {
                for column in [4, w - 4] {
                    let x = self.x + side * column;
                    let y = self.y + (w - column) / 2 - 7 - 8 * f;
                    let glass = self.lamp(f * 7 + column / 2 + side);
                    let p = &mut self.p;
                    if f == 0 && side == -1 && column == 4 {
                        p.rect(x - 2, y, 4, 7, 0x594845);
                        p.rect(x - 1, y + 1, 2, 2, glass);
                        p.pixel(x, y + 4, IVORY);
                    } else {
                        p.rect(x - 2, y, 4, 5, INK);
                        p.rect(x - 1, y + 1, 2, 3, glass);
                        p.line(x - 2, y + 5, x + 1, y + 5, IVORY);
                    }
                }
            }
        }
    }

    fn home(&mut self, floors: i32) {
        let (x, y) = (self.x, self.y);
        let w = if floors == 1 { 12 } else { 14 };
        let z = self.block(w, 8 * floors + 2, 0xffddaa, 0xc48d71, 0x984b3d);
        self.windows(w, floors, 0);
        let (eave, tile, ridge) = match self.seed % 3 {
            0 => (0x315471, 0x48809a, 0x8fc9ce),
            1 => (0x93453c, 0xcb5944, 0xffb066),
            _ => (0xad513a, 0xe97c46, 0xffc27a),
        };
        let p = &mut self.p;
        let a = w / 2 + 1;
        let b = a / 2;
        let rise = 8;
        let left = (x - a, z + b - rise);
        let right = (x + a, z - b - rise);
        let foot = (x, z + a);
        let far = (x + 2 * a, z);
        p.poly(&[(x - 2 * a, z), left, foot], IVORY);
        p.poly(&[left, right, far, foot], tile);
        for i in [2, 5, 8] {
            p.line(
                left.0 + i / 2,
                left.1 + i,
                right.0 + i / 2,
                right.1 + i,
                eave,
            );
        }
        p.line(x - 2 * a, z, left.0, left.1, eave);
        p.line(left.0, left.1, right.0, right.1, ridge);
        p.line(left.0, left.1, foot.0, foot.1, ridge);
        p.line(foot.0, foot.1, far.0, far.1, eave);
        p.rect(x - a - 1, z + b - 3, 3, 3, eave);
        p.rect(x + 3, z - 14, 3, 7, 0x895850);
        p.rect(x + 2, z - 15, 5, 2, IVORY);
        p.ellipse(x + 10, y + 4, 4, 2, 0x438062);
        p.ellipse(x + 9, y + 3, 3, 2, 0x9cca62);
    }

    fn shop(&mut self, floors: i32) {
        let (x, y) = (self.x, self.y);
        let z = self.block(14, 8 * floors + 3, 0xffe9bb, 0xb3ad9f, 0x649499);
        self.windows(14, floors, 1);
        let stripe = if self.seed & 1 == 0 {
            0xe65a4c
        } else {
            0x29898c
        };
        let glass = self.lamp(0);
        let p = &mut self.p;
        for side in [-1, 1] {
            // Keep the windows and fabric aligned to the same shopfront.
            for k in 1..14 {
                let u = x + k * side;
                let v = y + 7 - k / 2;
                p.line(u, v - 6, u, v - 1, if k % 4 == 1 { INK } else { glass });
            }
            for k in 0..=15 {
                let u = x + side * k;
                let v = y - 1 - k / 2;
                let fabric = if k / 3 % 2 == 0 { stripe } else { IVORY };
                p.line(u, v, u, v + 3, fabric);
                p.pixel(u, v + 4, 0x8a5053);
            }
        }
        // Rooftop sign and a single star.
        p.rect(x - 4, z - 6, 1, 6, INK);
        p.rect(x + 3, z - 6, 1, 6, INK);
        p.rect(x - 7, z - 10, 14, 9, INK);
        p.rect(x - 6, z - 9, 12, 7, stripe);
        p.line(x - 3, z - 6, x + 2, z - 6, LIGHT);
        p.line(x, z - 8, x - 1, z - 4, LIGHT);
        p.pixel(x - 2, z - 4, LIGHT);
        p.pixel(x + 1, z - 4, LIGHT);
    }

    fn stack(&mut self, dx: i32, base: i32, height: i32) {
        let x = self.x + dx;
        let top = base - height;
        let p = &mut self.p;
        p.rect(x - 3, top, 6, height, INK);
        for i in 0..height {
            let stripe = i % 8 < 3;
            p.rect(x - 2, top + i, 3, 1, if stripe { IVORY } else { 0xd56346 });
            p.pixel(x + 1, top + i, if stripe { 0xaaaca3 } else { 0x914847 });
        }
        p.rect(x - 4, top - 1, 8, 2, 0x435169);
        for i in 0..3 {
            let age = ((self.t.wrapping_add(self.seed) % 21 + i * 7) % 21) as i32;
            let color = match age {
                0..=6 => 0xe3d9c3,
                7..=13 => 0xc2c8c3,
                _ => 0xaabdc1,
            };
            p.ellipse(x + age * age / 40, top - 3 - age / 2, 2 + age / 8, 2, color);
        }
    }

    fn works(&mut self, floors: i32, power: bool) {
        let (x, y) = (self.x, self.y);
        let z = self.block(16, 8 + 3 * floors, 0xcd8560, 0x955753, 0x6a8991);
        let window = self.lamp(3);
        for side in [-1, 1] {
            for k in 2..15 {
                let u = x + k * side;
                let v = y + 8 - k / 2;
                self.p
                    .line(u, v - 8, u, v - 4, if k % 3 == 2 { INK } else { window });
                self.p.pixel(u, v - 9, IVORY);
            }
        }
        if power {
            self.stack(-6, z, 24);
            self.stack(5, z + 1, 19);
            // High-contrast enamel lightning insignia.
            self.p.ellipse(x, z + 10, 6, 6, INK);
            for i in -1..=1 {
                self.p.line(x + 1 + i, z + 6, x - 2 + i, z + 10, LIGHT);
                self.p.line(x - 2, z + 10, x + 2, z + 10, LIGHT);
                self.p.line(x + 2 + i, z + 10, x - 1 + i, z + 14, LIGHT);
            }
        } else {
            self.stack(5, z - 1, 8 + floors * 3);
            // Sawtooth skylights.
            for k in 0..floors {
                let u = x - 11 + 4 * k;
                let v = z + 2 * k;
                self.p.poly(
                    &[
                        (u, v),
                        (u, v - 5),
                        (u + 8, v - 9),
                        (u + 12, v - 2),
                        (u + 4, v + 2),
                    ],
                    0x3f5d72,
                );
                self.p.line(u, v - 5, u + 8, v - 9, IVORY);
            }
        }
    }

    fn tower(&mut self) {
        let (x, y) = (self.x, self.y);
        let p = &mut self.p;
        for side in [-1, 1] {
            let end = x + 7 * side;
            p.line(end, y, x, y - 9, INK);
            p.line(end, y - 12, x, y + 3, INK);
            p.rect(end - 1, y - 16, 3, 17, 0x456577);
            p.rect(end - 1, y - 16, 1, 16, IVORY);
            p.rect(end - 2, y, 5, 2, INK);
        }
        p.rect(x - 1, y - 15, 3, 19, 0x527889);
        p.line(x - 1, y - 15, x - 1, y + 3, IVORY);
        p.ellipse(x, y - 15, 10, 5, INK);
        for k in -10..=10 {
            let u = x + k;
            let v = y - 12 - k * k / 30;
            let steel = match k {
                -10 | 10 => INK,
                -9..=-6 => 0x72b6c8,
                -5..=-3 => 0x9ce2e5,
                -2..=4 => 0x45a0b6,
                _ => 0x32687e,
            };
            p.line(u, v - 12, u, v, steel);
            p.line(u, v - 7, u, v - 6, IVORY);
        }
        p.ellipse(x, y - 27, 11, 4, INK);
        p.poly(
            &[(x - 11, y - 27), (x, y - 35), (x + 11, y - 27), (x, y - 24)],
            0x994741,
        );
        p.poly(&[(x - 11, y - 27), (x, y - 35), (x - 2, y - 24)], 0xf18c55);
        p.line(x - 11, y - 27, x, y - 35, IVORY);
        p.rect(x - 1, y - 36, 3, 2, if self.night { LIGHT } else { INK });
    }
}
