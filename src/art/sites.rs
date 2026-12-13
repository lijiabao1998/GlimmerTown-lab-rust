//! Industrial yards, utilities and freight handling.
use super::*;

impl Plot<'_> {
    pub(super) fn mast(&mut self, h: i32) {
        let (x, y) = (self.x, self.y);
        self.p.rect(x - 1, y - h, 2, h, INK);
        self.p.line(x, y - h, x, y, 0xa1acb5);
        self.p.rect(
            x - 1,
            y - h - 2,
            3,
            3,
            if self.night && self.t % 15 < 9 {
                LIGHT
            } else {
                0xd55747
            },
        );
    }

    pub(super) fn stack(&mut self, h: i32, smoke: bool) {
        let (x, y) = (self.x, self.y - h);
        let p = &mut self.p;
        p.rect(x - 3, y, 6, h, INK);
        for j in 1..h - 1 {
            let stripe = j < 8 && j % 5 < 2;
            p.rect(x - 2, y + j, 4, 1, if stripe { 0xd95737 } else { 0x4d555e });
            p.pixel(x - 2, y + j, if stripe { IVORY } else { 0x929a9c });
        }
        p.rect(x - 4, y - 1, 8, 2, INK);
        if smoke {
            for i in 0..4 {
                let k = ((self.t.wrapping_add(self.seed) % 32 + i * 8) % 32) as i32;
                let a = x + k * k / 46;
                let b = y - 4 - k / 2;
                let c = [0xd9d8cd, 0xc9c9c4, 0xb5b7b4, 0xa8b1b2][k as usize / 8];
                p.ellipse(a, b, 2 + k / 11, 2 + k / 18, c);
                p.ellipse(a - 1, b - 1, 1 + k / 15, 1, mix(c, IVORY, 75));
            }
        }
    }

    fn tank(&mut self, r: i32, h: i32, color: u32) {
        let (x, y) = (self.x, self.y);
        let p = &mut self.p;
        p.ellipse(x, y, r, r / 2, INK);
        let dark = mix(color, INK, 124);
        for dx in -r..=r {
            let v = y + r / 2 - (dx * dx) / (2 * r);
            let c = if dx < -r / 2 {
                color
            } else if dx < 0 {
                mix(color, IVORY, 75)
            } else {
                dark
            };
            p.line(x + dx, v - h, x + dx, v - 1, c);
            p.pixel(x + dx, v - h / 2, IVORY);
        }
        p.ellipse(x, y - h, r, r / 2, INK);
        p.ellipse(
            x,
            y - h,
            r - 1,
            r / 2 - 1,
            if self.snow { SNOW } else { 0xbec7c5 },
        );
    }

    pub(super) fn water_tower(&mut self) {
        let (x, y) = (self.x, self.y);
        for d in [-1, 1] {
            self.p.line(x + d * 9, y, x, y - 14, INK);
            self.p.line(x + d * 9, y - 15, x, y + 4, INK);
            self.p.rect(x + d * 9 - 1, y - 19, 3, 20, 0x43627b);
            self.p.line(x + d * 9 - 1, y - 19, x + d * 9 - 1, y, IVORY);
            self.p.rect(x + d * 9 - 2, y, 5, 2, INK);
        }
        self.p.rect(x - 1, y - 19, 3, 24, 0x44697e);
        self.at(0, 0, 20).tank(12, 15, 0x489bac);
        self.p.poly(
            &[(x - 12, y - 35), (x, y - 44), (x + 12, y - 35), (x, y - 30)],
            if self.snow { SNOW } else { 0xa74d3e },
        );
        self.p.poly(
            &[(x - 12, y - 35), (x, y - 44), (x - 2, y - 31)],
            if self.snow { 0xcbdbe2 } else { 0xe48750 },
        );
        self.p.rect(x - 1, y - 45, 3, 3, self.light());
    }

    fn crane(&mut self, h: i32, color: u32) {
        let (x, y) = (self.x, self.y);
        let z = y - h;
        let d = if self.turn & 1 == 0 { 1 } else { -1 };
        let p = &mut self.p;
        for k in [-1, 1] {
            let a = x + k * 7;
            p.rect(a - 3, y - 2, 7, 4, INK);
            p.rect(a - 2, z, 5, h, INK);
            p.rect(a - 1, z, 3, h - 1, color);
            p.line(a - 1, z, a - 1, y - 3, mix(color, IVORY, 95));
            p.line(a, z, x, z - 11, INK);
            p.line(a, z, x - k * 7, y - 6, color);
        }
        p.line(x, z - 11, x + d * 27, z, INK);
        p.rect(x - 1, z - 12, 3, 13, color);
        let left = x + if d < 0 { -28 } else { -13 };
        p.rect(left, z - 2, 42, 6, INK);
        p.rect(left, z - 1, 42, 3, color);
        p.rect(left, z - 1, 42, 1, IVORY);
        p.rect(x - 4, z - 6, 9, 8, IVORY);
        p.rect(x - 3, z - 5, 7, 3, 0x436175);
        let a = x + d * 22;
        let b = z + 10 + (self.t % 24).abs_diff(12) as i32 / 2;
        p.line(a, z + 2, a, b, INK);
        p.rect(a - 2, b, 5, 2, 0xffb84a);
    }

    pub(super) fn site(&mut self, n: i32) {
        let r = 12 * n;
        self.diamond(r + 2, 0xbca27c);
        for k in [0, 9, 18] {
            let (x, y) = (self.x, self.y - k);
            for d in [-1, 1] {
                self.p.line(x, y + r, x + d * 2 * r, y, INK);
                self.p.line(x, y + r - 1, x + d * 2 * r, y - 1, 0xf5c161);
                for i in (0..2 * r - 7).step_by(8) {
                    let (a, b) = (x + i * d, y + r - i / 2);
                    self.p.line(a, b, a, b - 9, INK);
                    self.p.line(a, b - 1, a + 8 * d, b - 13, 0xa55b32);
                }
            }
        }
        self.crane(38, 0xe1a233);
    }

    // Shipping units are modelled with the same 2:1 projection as the quay;
    // the locking corners line up even on the uppermost tier of a stack.
    fn container(&mut self, c: u32) {
        let (u, v) = if self.turn & 1 == 0 { (10, 5) } else { (5, 10) };
        let x = self.x + u - v;
        let y = self.y + 7;
        let left = (x - 2 * u, y - u - 9);
        let right = (x + 2 * v, y - v - 9);
        let top = (self.x - u + v, self.y - 17);
        let deck = if self.snow { SNOW } else { mix(c, IVORY, 58) };
        self.p.poly(&[left, top, right, (x, y - 9)], deck);
        if !self.snow {
            // Rolled ribs run across the lid, perpendicular to the long side.
            let axis = if u > v { 1 } else { -1 };
            for k in (-7..8).step_by(3) {
                let (a, b) = (self.x + axis * k, self.y - 9 + k / 2);
                self.p
                    .line(a - axis * 4, b + 2, a + axis * 4, b - 2, mix(c, IVORY, 35));
            }
        }
        self.p.line(left.0, left.1, top.0, top.1, INK);
        self.p.line(top.0, top.1, right.0, right.1, INK);
        for (dir, width, base) in [(-1, 2 * u, c), (1, 2 * v, mix(c, INK, 84))] {
            for i in 0..=width {
                let (a, b) = (x + i * dir, y - i / 2);
                let tint = if i == 0 || i == width {
                    INK
                } else if i % 3 == 1 {
                    mix(base, INK, 34)
                } else {
                    base
                };
                self.p.rect(a, b - 8, 1, 8, tint);
                self.p.pixel(a, b - 9, mix(base, IVORY, 98));
                self.p.pixel(a, b, INK);
                if width == 10 {
                    // Twin doors, locking rods and yellow corner castings.
                    if i == 5 {
                        self.p.rect(a, b - 8, 1, 8, mix(base, INK, 115));
                    } else if matches!(i, 2 | 8) {
                        self.p.rect(a, b - 7, 1, 6, mix(base, IVORY, 64));
                        self.p.pixel(a, b - 3, 0xddae53);
                    }
                } else if i == 2 || i == width - 2 {
                    self.p.pixel(a, b - 7, deck);
                }
            }
        }
    }

    fn yard_loader(&mut self) {
        let mut ends = [self.point(0, -14, 0), self.point(0, 14, 0)];
        ends.sort_by_key(|p| p.1);
        let (a, b) = ends[0];
        let (x, y) = ends[1];
        for dx in [-6, 6] {
            for (u, v) in ends {
                self.p.rect(u + dx - 2, v - 21, 5, 23, INK);
                self.p.rect(u + dx - 1, v - 21, 3, 18, 0xd49425);
                self.p.rect(u + dx - 1, v - 21, 1, 17, 0xffdf6b);
                self.p.rect(u + dx - 3, v - 3, 7, 4, INK);
            }
            for j in 0..7 {
                self.p.line(
                    a + dx,
                    b - 24 + j,
                    x + dx,
                    y - 24 + j,
                    match j {
                        0 | 6 => INK,
                        1 => 0xffdc63,
                        _ => 0xe2a329,
                    },
                );
            }
        }
        self.p.rect(x - 8, y - 23, 17, 6, INK);
        self.p.rect(x - 7, y - 22, 15, 4, 0xe4a93a);
        self.p.rect(x - 5, y - 30, 11, 8, INK);
        self.p.rect(x - 4, y - 29, 9, 6, IVORY);
        self.p.rect(
            x - 3,
            y - 28,
            7,
            3,
            if self.night { 0xffdd9e } else { 0x486679 },
        );
        self.p.rect(x - 6, y - 16, 2, 4, 0x6b7271);
        self.p.rect(x + 3, y - 16, 3, 4, 0x9fa8a3);
        for side in [-1, 1] {
            let wheel = x + 6 * side;
            self.p.rect(wheel - 2, y - 5, 5, 4, 0xb0b7b6);
            self.p.pixel(wheel, y, 0x777875);
            self.p
                .pixel(wheel, y - 20, if self.night { LIGHT } else { IVORY });
        }
    }

    fn delivery_truck(&mut self, c: u32) {
        self.at(-3, 0, 2).container(c);
        for j in [-11, -7, 6] {
            let (x, y) = self.point(j, 4, 0);
            self.p.ellipse(x, y, 2, 2, INK);
            self.p.pixel(x, y, 0xc1bbb0);
        }
        let (x, y) = self.point(10, 0, 0);
        self.p.rect(x - 5, y - 10, 11, 12, INK);
        self.p.rect(x - 4, y - 9, 9, 10, 0xd8dcd8);
        self.p.rect(
            x - 4,
            y - 8,
            9,
            4,
            if self.night { 0x687988 } else { 0x44667a },
        );
        self.p.rect(x - 3, y - 2, 7, 2, 0x586477);
        self.p.rect(x - 4, y - 10, 9, 2, IVORY);
        self.p
            .pixel(x - 4, y - 1, if self.night { LIGHT } else { 0xe6b75c });
        self.p
            .pixel(x + 4, y - 1, if self.night { LIGHT } else { 0xe6b75c });
        for dx in [-4, 4] {
            self.p.rect(x + dx - 1, y, 3, 4, INK);
        }
    }

    fn gantry(&mut self, height: i32) {
        let (x, y) = (self.x, self.y);
        let z = y - height;
        let d = if self.turn & 1 == 0 { 1 } else { -1 };
        let p = &mut self.p;
        for sign in [-1, 1] {
            let a = x + 15 * sign;
            let b = y + 7 * sign;
            // A second, recessed pair of rails gives the crane its depth.
            let back = a + 11 * d;
            for j in -2i32..=2 {
                p.line(
                    back + j,
                    b - 7,
                    x + sign * 9 + 11 * d + j,
                    z - 1,
                    if j.abs() == 2 { INK } else { 0x742c2d },
                );
                p.line(
                    a + j,
                    b - 16,
                    back + j,
                    b - 22,
                    if j.abs() == 2 { INK } else { 0xac3d31 },
                );
            }
            p.rect(back - 3, b - 8, 7, 5, INK);
            p.rect(a - 3, b - 3, 7, 5, INK);
            p.rect(a - 2, b - 3, 5, 2, 0x977254);
            for dx in -3..=3 {
                p.line(
                    a + dx,
                    b - 4,
                    x + sign * 9 + dx,
                    z + 3,
                    match dx {
                        -3 | 3 => INK,
                        -2 => 0xee6e4e,
                        _ => 0xb83426,
                    },
                );
            }
            p.line(a, b - 14, x - sign * 5, z + 8, 0x782721);
            p.line(a, b - 15, x - sign * 5, z + 7, 0xde4d39);
            p.line(a + 1, b - 14, x - sign * 5 + 1, z + 8, 0x762827);
            // Saddle supports and a row of bright inspection steps.
            for k in 0..4 {
                let px = a - sign * (k + 1);
                let py = b - 9 - 6 * k;
                p.line(px - 2, py, px + 1, py - 1, 0xd36b50);
            }
            p.line(a - 2, b - 4, a + 2, b - 4, 0xe6b759);
            p.line(x + 5 * sign, z - 25, x + sign * 5, z + 7, INK);
            p.line(x + 6 * sign, z - 25, x + sign * 6, z + 7, 0xcc3e30);
        }
        for j in -3..=3 {
            p.line(
                x - 12,
                y - 26 + j,
                x + 12,
                y - 14 + j,
                if j == 3 || j == -3 { INK } else { 0xa1332c },
            );
            p.line(
                x - 8,
                z + 1 + j,
                x + 9,
                z + 10 + j,
                if j == 3 || j == -3 { INK } else { 0xc43b26 },
            );
            // The upper transverse girder connects the leg heads to the
            // machinery deck. The central beam remains visible behind it.
            p.line(
                x - 11,
                z + j,
                x + 11,
                z + 11 + j,
                match j {
                    -3 | 3 => INK,
                    -2 => 0xee7853,
                    _ => 0xa42b23,
                },
            );
        }
        // Lattice kingpost and two stays. The taller luffing crane raises
        // the end of its boom above the other cranes along the berth.
        let tip = if height >= 84 { 23 } else { -17 };
        let peak = z - if height >= 84 { 48 } else { 31 };
        let tip_x = x + d * tip;
        for i in -2..=2 {
            let color = match i {
                -2 | 2 => INK,
                -1 => 0xe05842,
                _ => 0x942524,
            };
            p.line(x + 7 * d + i, z - 5, tip_x + i, peak, color);
            p.line(x - 8 * d + i, z + 3, tip_x + i, peak + 8, color);
        }
        for k in 0..3 {
            let top = peak + 5 + 7 * k;
            let a = tip_x - d * tip * (top - peak) / (z - peak);
            p.line(a - 4, top, a + 5, top + 6, 0x912e24);
            p.line(a - 4, top + 5, a + 4, top, INK);
        }
        for offset in [0, 5] {
            p.line(tip_x, peak + offset, x + 31 * d, z - 15, INK);
            p.line(tip_x, peak + offset, x - 21 * d, z + 10, INK);
        }
        for i in -22i32..33 {
            let a = x + d * i;
            let b = z - i.div_euclid(2);
            p.rect(a, b - 3, 1, 8, INK);
            p.rect(
                a,
                b - 2,
                1,
                6,
                if i % 11 == 0 { 0x982c26 } else { 0xbc3323 },
            );
            p.pixel(a, b - 2, 0xf88158);
            p.pixel(a, b - 4, 0x692922);
            if i % 6 == 0 {
                p.line(a, b - 3, a, b - 5, INK);
            }
        }
        p.rect(tip_x - 2, peak - 2, 5, 5, INK);
        p.rect(tip_x - 1, peak - 1, 3, 3, 0xcc4730);
        if self.night && self.t % 32 < 8 {
            p.pixel(tip_x, peak - 2, 0xff8c5c);
        }
        let (a, b) = (x - 15 * d, z + 10);
        p.poly(
            &[
                (a - 9, b - 7),
                (a, b - 12),
                (a + 9, b - 8),
                (a + 9, b + 4),
                (a, b + 8),
                (a - 9, b + 3),
            ],
            INK,
        );
        p.poly(
            &[
                (a - 8, b - 7),
                (a, b - 11),
                (a + 8, b - 7),
                (a + 8, b + 3),
                (a, b + 7),
                (a - 8, b + 2),
            ],
            0xbabbb5,
        );
        p.poly(
            &[(a - 8, b - 7), (a, b - 11), (a + 8, b - 7), (a, b - 3)],
            if self.snow { SNOW } else { 0xeee8d3 },
        );
        p.poly(
            &[(a - 8, b - 7), (a, b - 3), (a, b + 6), (a - 8, b + 2)],
            0xf8f3df,
        );
        p.poly(
            &[(a + 8, b - 7), (a, b - 3), (a, b + 6), (a + 8, b + 2)],
            0xadafa7,
        );
        // Wrap an ivory operator's cab around the outboard platform.
        for j in -10i32..=10 {
            let sill = b + 7 - j.abs() / 2;
            let roof = b - 5 - j.abs() / 2;
            p.rect(
                a + j,
                roof,
                1,
                sill - roof + 1,
                if j < 0 { 0xf6f3e9 } else { 0xb9b9b0 },
            );
            p.pixel(a + j, roof, if j < 0 { IVORY } else { 0xd2cfc1 });
            p.pixel(a + j, sill, INK);
            p.rect(a + j, sill - 3, 1, 3, 0xb43a2a);
            p.pixel(a + j, sill - 3, 0xee6755);
        }
        for j in -7i32..=7 {
            let y = b - j.abs() / 2;
            p.rect(
                a + j,
                y - 2,
                1,
                4,
                if j == 0 {
                    0xd5d5c9
                } else if self.night && j == -5 {
                    LIGHT
                } else if j < 0 {
                    0xf3efe3
                } else {
                    0xc6c8c0
                },
            );
            p.pixel(a + j, y + 2, if j < 0 { 0xfdf9ec } else { 0xbdbcb8 });
        }
        let hook = x + 26 * d;
        let reach = z + 10 + (self.t % 72).abs_diff(36) as i32 / 2;
        p.line(hook, z - 12, hook, reach, INK);
        p.line(hook + 3, z - 13, hook + 3, reach, INK);
        p.rect(hook - 3, reach, 10, 4, INK);
        p.rect(hook - 2, reach + 1, 8, 2, 0xd9972f);
        p.rect(hook + 2, reach + 1, 2, 2, 0x5b462b);
    }

    fn ship(&mut self, n: i32) {
        let len = n * 10;
        let mut points = [
            self.point(-len, -9, 0),
            self.point(len - 6, -9, 0),
            self.point(len, 0, 0),
            self.point(len - 6, 9, 0),
            self.point(-len, 9, 0),
        ];
        for j in 0..10 {
            self.p.poly(
                &points,
                if j < 3 {
                    0x914032
                } else if j == 9 {
                    0xbbad93
                } else {
                    0x435969
                },
            );
            for pt in &mut points {
                pt.1 -= 1;
            }
        }
        self.at(-len + 10, 0, 10).house(7, 7, 13, White, Flat);
        self.at(-len + 10, 0, 23).mast(11);
        self.at(-len + 20, 0, 10).stack(17, false);
        self.at(len - 14, 0, 10).container(0xb15d3e);
    }

    fn loading_depot(&mut self, half: i32) {
        // A ribbed aluminium barrel roof, with spaced skylights and a
        // recessed roll-up door per delivery bay.
        self.house(half, 12, 20, Steel, Flat);
        let direction = if self.turn >= 2 { -1 } else { 1 };
        for j in -half..=half {
            let mut prev = None;
            for k in -12..=12 {
                let z = 20 + ((144 - k * k) as f32).sqrt() as i32 / 3;
                let (x, y) = self.point(direction * j, k, z);
                let c = if self.snow {
                    SNOW
                } else if j == half || j == -half {
                    INK
                } else if j.rem_euclid(17) == 0 && k.abs() <= 7 {
                    0x839296
                } else if j.rem_euclid(17) < 10 && (-5..=5).contains(&k) {
                    0xc5d4d7
                } else if k <= -7 {
                    0x8a9699
                } else if k <= 3 {
                    0x929e9e
                } else {
                    0xb2bdbc
                };
                if j == half {
                    self.p.rect(
                        x,
                        y,
                        1,
                        z - 20,
                        if k % 5 == 0 { 0x748b96 } else { 0xc1cfd2 },
                    );
                }
                if let Some((a, b)) = prev {
                    self.p.line(a, b + 1, x, y + 1, c);
                    self.p.line(a, b, x, y, c);
                }
                prev = Some((x, y));
            }
        }
        let sign = if matches!(self.turn, 0 | 3) { 1 } else { -1 };
        for j in (-half + 13..half - 2).step_by(25) {
            for i in -7..8 {
                let (x, y) = self.point(j + i, sign * 12, 0);
                self.p
                    .rect(x, y - 16, 1, 16, if i.abs() == 7 { INK } else { 0x484f57 });
                self.p.rect(
                    x,
                    y - 16,
                    1,
                    2,
                    if self.night && i.abs() == 6 {
                        LIGHT
                    } else {
                        0x85939a
                    },
                );
                self.p
                    .pixel(x, y - 1, if i % 2 == 0 { 0xf2c456 } else { INK });
            }
        }
    }

    fn yard_mast(&mut self, h: i32) {
        let (x, y) = (self.x, self.y);
        self.p.rect(x - 1, y - h, 3, h, INK);
        self.p.rect(x - 1, y - h + 1, 1, h - 2, 0x9c9b95);
        self.p.rect(x - 4, y - h - 1, 9, 5, INK);
        self.p.rect(
            x - 3,
            y - h,
            7,
            2,
            if self.night { 0xffd698 } else { 0xe2dfd0 },
        );
        self.p.pixel(x, y - h, INK);
        self.p.rect(x - 2, y - 4, 5, 5, 0x474b4f);
        self.p.rect(x - 1, y - 4, 3, 4, 0x929798);
        if self.night {
            for k in [-3, 2] {
                self.p.rect(x + k, y - h + 1, 2, 1, LIGHT);
            }
        }
    }
    fn yard_forklift(&mut self) {
        let (x, y) = (self.x, self.y);
        let s = if self.turn & 1 == 0 { 1 } else { -1 };
        // Rubber tyres straddle the axle below the pivot and operator.
        for i in [-5, 5] {
            self.p.ellipse(x + i, y - i * s / 2, 3, 4, INK);
            self.p.ellipse(x + i, y - i * s / 2, 1, 2, 0xa39d8b);
        }
        for i in -7i32..=7 {
            let (a, b) = (x + s * i, y - i.div_euclid(2));
            self.p.rect(a, b - 9, 1, 8, INK);
            self.p
                .rect(a, b - 8, 1, 6, if i < 0 { 0xdf9125 } else { 0xf0bc3d });
            self.p.pixel(a, b - 8, 0xffdf83);
        }
        self.p.rect(x - 4, y - 15, 8, 9, INK);
        self.p.rect(x - 3, y - 14, 6, 6, 0x46647a);
        self.p.rect(x - 4, y - 16, 8, 2, 0xf5cd65);
        self.p.rect(x + 8 * s - 1, y - 19, 3, 16, INK);
        self.p.line(x - 2 * s, y - 7, x + 8 * s, y - 18, 0xffdb73);
        self.p.line(x + 8 * s, y - 7, x + 14 * s, y - 10, INK);
        self.p
            .pixel(x - 4, y - 14, if self.night { LIGHT } else { IVORY });
    }

    fn transfer_yard(&mut self, r: i32) {
        // Grade-separated hoist rails across two freight sidings. Unlike
        // the road depot, the shed runs perpendicular to the loading bays.
        for track in [-29, -9] {
            for k in (-r + 5..r - 3).step_by(4) {
                let (a, b) = self.point(k, track - 6, 0);
                let (c, d) = self.point(k, track + 6, 0);
                self.p.line(a, b, c, d, 0x4d4542);
            }
            for v in [track - 4, track + 4] {
                let (a, b) = self.point(-r + 3, v, 0);
                let (c, d) = self.point(r - 3, v, 0);
                self.p.line(a, b, c, d, INK);
                self.p.line(a, b - 1, c, d - 1, 0xb9b8a9);
            }
            for k in [-42, -19, 4] {
                let c = [0x497293, 0x984230, 0x727c7e][((k + track).rem_euclid(3)) as usize];
                let mut wagon = self.at(k, track, 0);
                for i in [-8, 8] {
                    let (x, y) = wagon.point(i, 4, 1);
                    wagon.p.ellipse(x, y, 2, 2, INK);
                }
                wagon.at(0, 0, 3).container(c);
            }
        }
        let mut shed = self.at(r - 15, 0, 0);
        shed.turn = (shed.turn + 1) % 4;
        shed.house(r - 6, 12, 20, White, Flat);
        for u in [-42i32, -19, 4] {
            for v in [14, 27, 40] {
                let c = [0xa44430, 0x3d716b, 0x7494a7, 0xb5613f][((u + v).rem_euclid(4)) as usize];
                self.at(u, v, 0).container(c);
            }
        }
        for u in [-43, -4] {
            for offset in [-13, 13] {
                for v in [-45, 19] {
                    let (x, y) = self.point(u + offset, v, 0);
                    self.p.rect(x - 3, y - 37, 7, 38, INK);
                    self.p.rect(x - 2, y - 36, 5, 33, 0xbcbcb7);
                    self.p.rect(x - 2, y - 35, 2, 31, IVORY);
                    self.p.rect(x - 4, y - 4, 9, 5, INK);
                    self.p.rect(x - 3, y - 6, 7, 3, 0xad402c);
                }
                for v in -48..=22 {
                    let (x, y) = self.point(u + offset, v, 38);
                    self.p.rect(x, y - 3, 1, 8, INK);
                    self.p.rect(x, y - 2, 1, 6, 0xa6a396);
                    self.p.rect(x, y - 2, 1, 2, IVORY);
                }
            }
            let v = if u < -20 { -23 } else { 2 };
            for j in -13..=13 {
                let (x, y) = self.point(u + j, v, 36);
                self.p.rect(x, y - 2, 1, 6, INK);
                self.p.rect(x, y - 1, 1, 4, 0xc3beba);
                if j.abs() == 8 {
                    self.p.line(x, y + 3, x, y + 19, INK);
                    self.p.rect(x - 2, y + 19, 5, 2, 0xe3ab52);
                }
            }
            let (x, y) = self.point(u - 7, v, 31);
            self.p.rect(x - 5, y - 4, 11, 8, INK);
            self.p.rect(x - 4, y - 3, 9, 6, 0xe2e1d9);
            self.p.rect(
                x - 3,
                y - 2,
                7,
                3,
                if self.night { LIGHT } else { 0x39627b },
            );
        }
        self.at(23, r - 16, 0).house(11, 10, 24, White, Flat);
        self.at(-r + 8, 39, 0).yard_mast(43);
        self.at(-9, 52, 0).yard_mast(40);
    }

    pub(super) fn freight(&mut self, n: i32, id: &str) {
        let port = matches!(
            id,
            "port" | "dock" | "containerPort" | "bulkTerminal" | "shipyard"
        );
        let r = 16 * n - 2;
        self.diamond(r, 0x656367);
        for lane in [-r + 7, r - 9] {
            let (x, y) = self.point(-r + 3, lane, 0);
            let (a, b) = self.point(r - 3, lane, 0);
            self.p.line(x, y, a, b, 0x46494d);
            for j in (-r + 6..r - 5).step_by(10) {
                let (x, y) = self.point(j, lane - 2, 0);
                let (a, b) = self.point(j + 4, lane - 2, 0);
                self.p.line(x, y, a, b, 0xd9d5ba);
            }
        }
        for k in [-r + 4, r - 4] {
            let (a, b) = self.point(k, -r, 0);
            let (c, d) = self.point(k, r, 0);
            self.p.line(a, b, c, d, 0xd9d5b6);
            for i in (-r + 6..r - 5).step_by(12) {
                let (x, y) = self.point(k, i, 0);
                self.p.line(x, y, x + 4, y - 2, 0xe9bc52);
            }
        }
        if id == "intermodalHub" && n >= 4 {
            self.transfer_yard(r);
            return;
        }
        if id == "shipyard" {
            self.diamond(r - 9, 0x597f8c);
            self.ship(n);
            self.at(-r + 12, r - 13, 0).gantry(47);
            self.at(r - 16, 0, 0).house(11, 20, 12, Steel, Saw);
            return;
        }
        if n > 1 && !port {
            // The distribution warehouse and delivery bays run along one
            // edge so the paved turning lane stays open to the street.
            self.at(0, -r + 15, 0).loading_depot(r - 7);
            if n > 2 {
                for (idx, i) in (-r + 20..r - 11).step_by(25).enumerate() {
                    let offset = if idx % 3 == 0 { 5 } else { 0 };
                    let mut truck = self.at(i, -r + 39 + offset, 0);
                    truck.turn = (truck.turn + 1) % 4;
                    truck.delivery_truck([0xf3efe1, 0x466580, 0xd7d7c9, 0x3d679c][idx % 4]);
                }
            }
        }
        let mut stacks = Vec::new();
        let columns = n;
        let rows = if port { n } else { n - 1 };
        for i in 0..columns {
            for j in 0..rows {
                let a = 22 * i - (columns - 1) * 11;
                let b = if port {
                    15 * j - (rows - 1) * 7 + 4
                } else {
                    14 * j - (rows - 1) * 7 + 10
                };
                if a.abs() + 11 > r || b.abs() + 6 > r {
                    continue;
                }
                stacks.push((a, b, i, j));
            }
        }
        stacks.sort_unstable_by_key(|&(a, b, ..)| self.point(a, b, 0).1);
        let colors = [
            0x963f32, 0xb65335, 0xdba947, 0x396589, 0xd6d7ce, 0x39746b, 0x44688a, 0xae653e,
            0xcaccbf, 0x6c7f88, 0x42806e,
        ];
        for (a, b, i, j) in stacks {
            let hash = self
                .seed
                .wrapping_add((i * 113 + j * 19 + 3) as u32)
                .wrapping_mul(0x97dc153b);
            let height = if port {
                if j == rows - 1 || (i + j) % 4 == 0 {
                    1
                } else {
                    2
                }
            } else {
                2 + u32::from(hash % 3 == 1)
            };
            for k in 0..height {
                let c = if port && n >= 4 && k + 1 == height {
                    match j {
                        0 | 1 => [0xa95436, 0x426b8d, 0x456387, 0x87888a, 0xb86945][i as usize % 5],
                        2 => [0x428474, 0x4d7496, 0x9d9a89, 0x417060, 0xbd6d40][i as usize % 5],
                        _ => [0x37716d, 0x527da0, 0xe2e2de, 0xe1dfd5, 0xb56638][i as usize % 5],
                    }
                } else if !port && k + 1 == height {
                    [0xab4531, 0x376d63, 0xad5241, 0xd6a543, 0x486e90][((j + 2 * i) as usize) % 5]
                } else {
                    colors[((hash >> 8) as usize + 5 * k as usize) % colors.len()]
                };
                self.at(a, b, k as i32 * 9).container(c);
            }
        }
        if port {
            if n >= 4 {
                self.at(-r + 12, -13, 0).yard_mast(45);
            }
            let count = n.min(3);
            // Leave space for the jib when viewed end-on at the smallest quay.
            let berth = if n == 1 { -2 } else { -r / 3 - 6 };
            for j in 0..count {
                let stride = (r / 3).min(25);
                let (du, dv, high) = if n >= 4 {
                    [(-3, -2, 84), (2, -12, 77), (-5, -13, 78)][j as usize]
                } else {
                    (
                        0,
                        0,
                        if n == 1 {
                            47
                        } else {
                            54 + n * 5 + if j == 0 { 15 } else { 0 }
                        },
                    )
                };
                self.at((2 * j + 1 - count) * stride + du, berth + dv, 0)
                    .gantry(high);
            }
            if n >= 3 {
                self.at(r - 22, -r + 16, 0).house(7, 7, 24, White, Flat);
                self.at(-r + 21, r / 3, 0).delivery_truck(0xb44432);
            }
        }
        if n > 1 {
            for i in [-1, 1] {
                if port {
                    self.at(i * r / 2 + 5, r / 2, 4).yard_loader();
                    if n >= 4 {
                        self.at(i * r / 2 + 8, r / 6, 4).yard_loader();
                    }
                } else {
                    self.at(i * r / 3, r / 2 + 4, 0).yard_forklift();
                }
            }
            for j in (-r + 16..r - 13).step_by(34) {
                if port && n >= 4 && j > 0 {
                    continue;
                }
                if n >= 4 && j.abs() <= 15 {
                    continue;
                }
                self.at(j, r - 17, 0)
                    .delivery_truck(if j.rem_euclid(4) < 2 {
                        0x526f83
                    } else {
                        0xe1e2da
                    });
            }
            if port && n >= 4 {
                // Gate canopy and the lane between the dispatch office and
                // security hut. Line up compact cars nose-in with the kerb.
                let mut gate = self.at(-r + 21, r - 14, 0);
                for u in [-13, 13] {
                    let (x, y) = gate.point(u, 0, 0);
                    gate.p.rect(x - 1, y - 19, 3, 20, INK);
                    gate.p.rect(x, y - 18, 1, 18, 0xcf5040);
                }
                gate.at(0, 0, 18).house(16, 7, 3, White, Flat);
                for (j, paint) in [0x853834, 0xc8cac4, 0x354b64, 0xaea780]
                    .into_iter()
                    .enumerate()
                {
                    let u = 8 + 10 * j as i32;
                    let (a, b) = self.point(u - 5, r - 6, 0);
                    let (c, d) = self.point(u - 5, r - 22, 0);
                    self.p.line(a, b, c, d, 0xd6d2ba);
                    let (x, y) = self.point(u, r - 13, 0);
                    let axis = if self.turn & 1 == 0 { 1 } else { -1 };
                    for k in -5i32..=5 {
                        let left = x + axis * k;
                        let row = y - k / 2;
                        self.p.rect(left, row - 5, 1, 7, INK);
                        self.p.rect(left, row - 5, 1, 5, paint);
                        if k.abs() <= 3 {
                            self.p.rect(
                                left,
                                row - 7,
                                1,
                                3,
                                if k.abs() == 3 {
                                    0x83a1b6
                                } else {
                                    mix(paint, IVORY, 79)
                                },
                            );
                        }
                    }
                }
                self.at(r - 19, r - 15, 0).house(15, 11, 12, White, Hip);
            } else if n < 4 {
                self.at(r - 13, r - 14, 0).house(10, 11, 17, White, Flat);
            }
            if n > 2 {
                for i in (-r + 18..r - 17).step_by(11) {
                    let (x, y) = self.point(r - 8, i, 0);
                    self.p.line(x - 4, y - 2, x + 3, y + 2, 0xd0cfae);
                    if i.rem_euclid(3) != 0 {
                        let c = [0x994035, 0xf5f1e5, 0x43546b, 0xad7148][i.rem_euclid(4) as usize];
                        self.p.rect(x - 4, y - 6, 9, 5, INK);
                        self.p.rect(x - 3, y - 6, 7, 4, c);
                        self.p.rect(x - 2, y - 7, 4, 3, 0x789bb0);
                    }
                }
                if port {
                    self.at(r - 8, -r / 3, 0).yard_mast(49);
                    self.at(5, 5, 0).yard_mast(43);
                    self.at(-r + 8, 36, 0).yard_mast(45);
                    self.at(26, 56, 0).yard_mast(42);
                    let mut office = self.at(-r / 5, r - 16, 0);
                    office.house(14, 10, 24, White, Flat);
                    // A red band and small illuminated clerestory windows draw
                    // attention to the port office among the articulated lorries.
                    let (u, v) = if office.turn & 1 == 0 {
                        (14, 10)
                    } else {
                        (10, 14)
                    };
                    for side in [-1, 1] {
                        let width = if side < 0 { u * 2 } else { v * 2 };
                        for i in 1..width {
                            let x = office.x + u - v + side * i;
                            let y = office.y + (u + v) / 2 - i / 2;
                            office.p.rect(
                                x,
                                y - 23,
                                1,
                                22,
                                if side < 0 { 0xdfded6 } else { 0xadaba1 },
                            );
                            office
                                .p
                                .pixel(x, y - 22, if side < 0 { 0xbc4c3e } else { 0x7a403a });
                            if i % 6 <= 2 {
                                for z in [5, 12, 19] {
                                    let c = if office.night && (i / 6 + z) % 3 != 1 {
                                        LIGHT
                                    } else if side < 0 {
                                        0x537391
                                    } else {
                                        0x4b5865
                                    };
                                    office.p.rect(x, y - z, 1, 2, c);
                                }
                            }
                        }
                    }
                } else {
                    self.at(r - 13, -r + 15, 0).house(10, 10, 16, White, Flat);
                    self.at(-r + 9, 1, 0).yard_mast(42);
                    self.at(r - 7, 12, 0).yard_mast(40);
                    self.at(r / 4, r - 16, 0).delivery_truck(0xedece8);
                }
                for u in (-r + 3..r - 3).step_by(5) {
                    let (x, y) = self.point(u, r - 2, 0);
                    let (a, b) = self.point((u + 5).min(r - 2), r - 2, 0);
                    self.p.line(x, y - 4, a, b - 4, 0xa2a595);
                    self.p.line(x, y - 2, a, b - 2, 0x727b79);
                    self.p.rect(x, y - 5, 1, 6, 0x444950);
                }
            }
            for j in (-r + 8..r - 4).step_by(15) {
                if j.abs() > 15 && (!port || j < 0) {
                    self.at(j, r - 5, 0).tree(if port { 4 } else { 5 });
                }
            }
        } else {
            self.at(0, 0, 0).container(0xc74d37);
        }
    }

    fn railway_platforms(&mut self, r: i32) {
        // The platforms are open along their length, with a separate
        // shelter at the platform ends and a break between carriages.
        for track in [-58, -38, -18] {
            for k in [-4, 4] {
                let (a, b) = self.point(-r, track + k, 0);
                let (c, d) = self.point(r, track + k, 0);
                self.p.line(a, b, c, d, INK);
                self.p.line(a, b - 1, c, d - 1, 0xcbcac2);
            }
            for j in -r + 3..r - 3 {
                let (x, y) = self.point(j, track, 0);
                let q = (j + r).rem_euclid(35);
                if q == 0 {
                    self.p.rect(x, y - 5, 1, 5, INK);
                    continue;
                }
                let nose = (r - 4 - j).clamp(0, 5);
                self.p.rect(x, y - 7 - nose, 1, nose + 8, INK);
                self.p.rect(x, y - 6 - nose, 1, nose + 6, 0xe3e6df);
                self.p.rect(x, y - 6 - nose, 1, 2, 0xf8f9f5);
                self.p.pixel(x, y - 3, 0x44649a);
                if q % 5 != 0 && nose == 5 {
                    self.p
                        .rect(x, y - 9, 1, 3, if self.night { 0xffe6a0 } else { 0x436179 });
                } else if nose < 5 {
                    self.p.rect(x, y - 6 - nose, 1, 3, 0x46586e);
                }
            }
            for j in (30..r - 6).step_by(20) {
                let (x, y) = self.point(j, track + 8, 0);
                self.p.rect(x - 1, y - 17, 3, 18, INK);
                self.p.rect(x, y - 17, 1, 16, 0xb5bdbe);
                self.p
                    .pixel(x, y - 15, if self.night { LIGHT } else { 0x6a8da7 });
            }
            for j in 25..r - 7 {
                let (x, y) = self.point(j, track + 8, 17);
                self.p.rect(x, y - 2, 1, 6, INK);
                self.p.rect(x, y - 1, 1, 4, 0xd8dddc);
                self.p.pixel(x, y - 1, IVORY);
            }
        }
    }

    fn railway_forecourt(&mut self, r: i32) {
        for i in -r + 7..r - 5 {
            let (x, y) = self.point(i, 52, 0);
            self.p.rect(x, y - 7, 1, 15, 0x4f545a);
            if i.rem_euclid(9) < 5 {
                self.p.pixel(x, y, 0xd5d0b8);
            }
            self.p.pixel(x, y + 6, 0xbdb8ad);
            self.p.pixel(x, y - 7, 0xdedcd3);
        }
        for i in 0..9 {
            let a = -r + 14 + i * 10;
            let (x, y) = self.point(a - 5, 57, 0);
            let (u, v) = self.point(a - 5, r - 4, 0);
            self.p.line(x, y, u, v, 0xd7d3b8);
            if i == 2 || i == 7 {
                continue;
            }
            let c = [0xdccfa9, 0xa33a31, 0x457096, 0x2f445a, 0xe4e1d8][(i as usize + 2) % 5];
            for j in -6i32..=6 {
                let (x, y) = self.point(a, 65 + j, 0);
                self.p.rect(x - 1, y - 4, 3, 6, INK);
                self.p.rect(x, y - 4, 2, 4, c);
                if j.abs() < 4 {
                    self.p.rect(
                        x,
                        y - 6,
                        2,
                        3,
                        if j.abs() == 3 {
                            0x85a2ac
                        } else {
                            mix(c, IVORY, 55)
                        },
                    );
                }
            }
        }
        // Passengers, clipped trees and road signs on the pedestrian island.
        for j in (-r + 8..=20).step_by(11) {
            if (-35..-15).contains(&j) {
                continue;
            }
            self.at(j, 38, 0).tree(4);
        }
        for j in [-36, -30, -25, -22, -15, 16, 23, 47] {
            let (x, y) = self.point(j, 39 + (j % 3), 0);
            self.p.rect(x - 1, y - 4, 3, 5, INK);
            self.p.rect(
                x - 1,
                y - 5,
                3,
                3,
                if j % 2 == 0 { 0xbd4939 } else { 0x475a88 },
            );
            self.p.rect(x, y - 7, 2, 2, 0xefbd92);
        }
        for j in [-46, 13, 52] {
            self.at(j, 44, 0).yard_mast(20);
        }
        for j in [29, 54] {
            for i in -11i32..=11 {
                let (x, y) = self.point(j + i, 58, 0);
                self.p.rect(x, y - 11, 1, 12, INK);
                self.p.rect(x, y - 10, 1, 9, 0xe3e4dd);
                self.p.rect(x, y - 10, 1, 2, IVORY);
                if i.rem_euclid(5) > 0 {
                    self.p
                        .rect(x, y - 8, 1, 4, if self.night { LIGHT } else { 0x31485c });
                }
                self.p.pixel(x, y - 3, 0x367b95);
            }
            for k in [-8, 8] {
                let (x, y) = self.point(j + k, 58, 0);
                self.p.ellipse(x, y, 2, 2, INK);
            }
        }
    }

    fn concourse(&mut self, n: i32) {
        let r = n * 16 - 3;
        self.diamond(r, 0x90928f);
        let front = matches!(self.turn, 0 | 3);
        if front {
            self.railway_platforms(r);
        } else {
            self.railway_forecourt(r);
        }
        let (ax, ay) = (-21, -17);
        let len = 43i32;
        let radius = 31i32;
        self.at(ax, ay, 0).house(len, radius, 22, White, Flat);
        let side = if self.turn & 1 == 0 { 1 } else { -1 };
        let (x, y) = self.point(ax, ay, 22);
        // Join the projected ribs vertically so the curved glass has no
        // holes at steep tangents. The end screen has a coarser square grid.
        for j in -len..=len {
            let (a, b) = (x + side * j, y + j.div_euclid(2));
            let mut prev = None;
            for k in -radius..=radius {
                let z = (((radius * radius - k * k) as f32).sqrt() * 0.93) as i32;
                let u = a - k * side;
                let v = b + k.div_euclid(2);
                if j == len {
                    for i in -21i32..=z {
                        let c = if k.rem_euclid(8) == 0 || i % 8 == 0 || k.abs() == radius {
                            0xe1ede9
                        } else if self.night && i < 0 && k.rem_euclid(13) < 5 {
                            LIGHT
                        } else {
                            0x83a9be
                        };
                        self.p.pixel(u, v - i, c);
                    }
                }
                let c = if j == len || j == -len {
                    0xeff7f3
                } else if (j + len) % 10 == 0 {
                    0x8ea4af
                } else if self.snow && k.abs() < 18 {
                    SNOW
                } else if k < -14 {
                    0xafc4d0
                } else if k < -5 {
                    0xc1d4dd
                } else if k < 8 {
                    0xd6e4ec
                } else {
                    0xe2ebf0
                };
                let row = v - z;
                if let Some(last) = prev {
                    self.p.line(u, row.min(last), u, row.max(last) + 1, c);
                }
                prev = Some(row);
            }
        }
        if front {
            self.at(ax, 24, 0).house(len, 12, 24, White, Flat);
            for j in -len + 1..len {
                let (x, y) = self.point(j + ax, 36, 0);
                let strip = (j + len) % 6;
                let c = if strip == 0 {
                    0xf1efea
                } else if self.night && (j + len) % 17 < 7 {
                    LIGHT
                } else {
                    0x88aabd
                };
                self.p.rect(x, y - 21, 1, 20, c);
                self.p.pixel(x, y - 11, 0xd7e3e2);
                if (-14..14).contains(&j) {
                    self.p.rect(x, y - 17, 1, 4, 0x2f4961);
                    if strip % 3 != 0 {
                        self.p.pixel(x, y - 16, IVORY);
                    }
                }
                if (j + len) % 24 < 11 {
                    for k in -4..=3 {
                        let (u, v) = self.point(j + ax, 24 + k, 25);
                        self.p.pixel(u, v, 0xafc8d2);
                    }
                }
            }
            self.railway_forecourt(r);
        } else {
            self.railway_platforms(r);
        }
    }

    pub(super) fn station(&mut self, n: i32, id: &str) {
        let r = n * 16 - 2;
        if id == "hsrStation" && n >= 5 {
            self.concourse(n);
            return;
        }
        let airport = matches!(id, "airport" | "megaport");
        self.diamond(r, 0x868c8d);
        for k in [-6, -2, 2, 6] {
            let (a, b) = self.point(-r, r - 8 + k, 0);
            let (c, d) = self.point(r, r - 8 + k, 0);
            self.p.line(a, b, c, d, if airport { IVORY } else { INK });
        }
        if id == "parking" {
            for i in -n..=n {
                let mut car = self.at(8 * i, 0, 0);
                car.container(if i % 2 == 0 { 0xd05b43 } else { 0x487ab1 });
            }
            return;
        }
        let old = matches!(id, "station" | "grandStation" | "stPancras");
        self.at(0, -6, 0).house(
            r - 2,
            (r - 8).max(5),
            15 + n * 2,
            if old { Brick } else { White },
            if old { Slate } else { Flat },
        );
        if airport {
            self.at(r - 8, -6, 18).house(4, 4, 30, White, Flat);
            self.at(r - 8, -6, 48).house(7, 7, 10, Glass, Flat);
            self.at(r - 8, -6, 58).mast(13);
        } else {
            self.at(0, -6, 15 + n * 2).house(r - 5, 5, 8, Glass, Hip);
            let (x, y) = self.point(0, r - 8, 0);
            let sign = if self.turn & 1 == 0 { 1 } else { -1 };
            for i in -r + 4..r - 3 {
                let a = x + i * sign;
                let b = y + i / 2;
                self.p.line(a, b - 9, a, b - 1, 0xe5e6de);
                self.p.pixel(a, b - 2, 0xbf4337);
                if i % 4 != 0 {
                    self.p.line(
                        a,
                        b - 7,
                        a,
                        b - 5,
                        if self.night { LIGHT } else { 0x375068 },
                    );
                }
            }
        }
    }

    pub(super) fn industrial(&mut self, n: i32, id: &str) {
        let r = 16 * n - 3;
        self.diamond(r + 1, 0x92958b);
        match id {
            "solar" | "solarFarm" => {
                for j in (-r + 5..r).step_by(10) {
                    let (x, y) = self.point(0, j, 4);
                    let sign = if self.turn & 1 == 0 { 1 } else { -1 };
                    for k in -r + 3..r - 3 {
                        let a = x + sign * k;
                        let b = y + k / 2;
                        if k % 9 == 0 {
                            self.p.rect(a, b, 1, 5, INK);
                        }
                        self.p
                            .line(a, b - 7, a, b, if k % 7 == 0 { 0x7c9daf } else { 0x2c4f76 });
                        self.p.pixel(a, b - 7, 0xb0c9dd);
                    }
                }
            }
            "wind" | "offshoreWind" | "windmill" => {
                let (x, y) = (self.x, self.y - 37);
                if id == "windmill" {
                    self.house(8, 8, 28, Brick, Hip);
                } else {
                    self.p.rect(x - 2, y, 5, 38, 0x96b0b5);
                    self.p.rect(x - 2, y, 2, 38, IVORY);
                }
                let blades = if id == "windmill" { 4 } else { 3 };
                for j in 0..blades {
                    let t = j as f32 * std::f32::consts::TAU / blades as f32 + self.t as f32 * 0.08;
                    let (a, b) = (x + (t.cos() * 21.) as i32, y + (t.sin() * 21.) as i32);
                    self.p.line(x, y, a, b, INK);
                    self.p.line(x, y - 1, a, b - 1, IVORY);
                    self.p.line(x + 1, y, a + 1, b, IVORY);
                }
                self.p.ellipse(x, y, 3, 3, 0xca5e3e);
            }
            "nuclear" | "smr" => {
                self.house(r - 1, r - 2, 12, Steel, Flat);
                for side in [-1, 1] {
                    let (x, y) = self.point(side * r / 2, 0, 12);
                    for k in 0..34 {
                        let w = 7 + (k - 23) * (k - 23) / 72;
                        self.p.rect(x - w, y - k, 2 * w, 1, 0x839199);
                        self.p.rect(x - w, y - k, w, 1, 0xd5d6ce);
                    }
                    self.p.ellipse(x, y - 34, 9, 4, 0x535e6b);
                }
            }
            "farm" | "bigFarm" | "ranch" | "cgarden" => {
                self.diamond(r, 0x996642);
                for i in (-r + 2..r).step_by(4) {
                    let (a, b) = self.point(i, -r, 0);
                    let (c, d) = self.point(i, r, 0);
                    self.p.line(
                        a,
                        b,
                        c,
                        d,
                        if self.snow {
                            SNOW
                        } else if self.season == 2 {
                            0xd8b044
                        } else {
                            0x80aa4e
                        },
                    );
                }
                self.at(-r / 2, -r / 2, 0).house(9, 8, 11, Brick, Tile);
                self.at(0, -r / 2, 0).tank(5, 18, 0xb7b7a9);
            }
            "oilwell" | "gaswell" | "mine" => {
                for d in [-1, 1] {
                    self.p
                        .line(self.x + d * 13, self.y, self.x, self.y - 39, INK);
                    for j in 1..6 {
                        self.p.line(
                            self.x + d * (13 - j * 2),
                            self.y - 6 * j,
                            self.x - d * (11 - j * 2),
                            self.y - 6 * j - 6,
                            0x654740,
                        );
                    }
                }
                self.mast(42);
            }
            "gasDepot" | "fuelDepot" | "grainSilo" | "sewage" | "waterTreatment"
            | "serviceReservoir" | "reclaimedWater" | "advancedSewage" | "desalination"
            | "brewery" => {
                for i in -n + 1..n {
                    self.at(11 * i, -11 * i, 0).tank(
                        9,
                        if id == "grainSilo" { 32 } else { 13 },
                        0x86a1ac,
                    );
                }
            }
            "distSubstation" | "switchingStation" | "substation" | "hvSubstation"
            | "gridControl" | "bess" | "microgrid" => {
                self.house(r - 2, r - 3, 10, Steel, Flat);
                for i in [-7, 7] {
                    self.at(i, 0, 10).mast(16);
                }
                self.p
                    .line(self.x - 7, self.y - 27, self.x + 7, self.y - 20, INK);
                self.p
                    .line(self.x - 7, self.y - 24, self.x + 7, self.y - 17, INK);
            }
            "hydro" | "pumpedStorage" | "levee" | "riverIntake" => {
                self.diamond(r, 0x4992ac);
                self.house(r, 5, 11, Steel, Flat);
                for k in -n..=n {
                    self.at(k * 10, 0, 11).house(3, 5, 5, Stone, Flat);
                }
            }
            "warehouse" | "coldStorage" | "distributionCenter" | "datacenter" | "kitchen"
            | "pumpStation" | "groundwater" | "boosterStation" | "sewerLift" | "valveStation"
            | "utilityPortal" => {
                self.house(r, r - 1, 12 + n, Steel, Flat);
                self.at(0, 0, 12 + n).tank(6, 6, 0x6d96a7);
            }
            _ => {
                let plant = matches!(
                    id,
                    "plant"
                        | "battersea"
                        | "ccgt"
                        | "geo"
                        | "biomass"
                        | "peaker"
                        | "wasteIncinerator"
                );
                self.house(
                    r,
                    r - 2,
                    12 + 3 * n,
                    if plant { Steel } else { Brick },
                    if plant { Flat } else { Saw },
                );
                for i in [-1, 1] {
                    self.at(i * r / 2, -5, 14 + 3 * n)
                        .stack(21 + n * 3, plant || id == "refinery");
                }
                if plant {
                    let (x, y) = (self.x, self.y - 3);
                    self.p.ellipse(x, y, 6, 6, INK);
                    for i in -1..=1 {
                        self.p.line(x + i + 1, y - 4, x + i - 2, y, LIGHT);
                        self.p.line(x - 2, y, x + 2, y, LIGHT);
                        self.p.line(x + i + 2, y, x + i - 1, y + 4, LIGHT);
                    }
                }
            }
        }
    }
}
