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
        let deck = if self.snow { SNOW } else { mix(c, IVORY, 79) };
        self.p.poly(&[left, top, right, (x, y - 9)], deck);
        if !self.snow {
            // Rolled ribs run across the lid, perpendicular to the long side.
            let axis = if u > v { 1 } else { -1 };
            for k in (-7..8).step_by(3) {
                let (a, b) = (self.x + axis * k, self.y - 9 + k / 2);
                self.p
                    .line(a - axis * 4, b + 2, a + axis * 4, b - 2, mix(c, IVORY, 54));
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
                    mix(base, INK, 49)
                } else {
                    base
                };
                self.p.rect(a, b - 8, 1, 8, tint);
                self.p.pixel(a, b - 9, mix(base, IVORY, 98));
                self.p.pixel(a, b, INK);
                if i == 2 || i == width - 2 {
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
            if self.night { 0x788fa0 } else { 0x486679 },
        );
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
        for j in [-7, 6] {
            p.line(x + j, z - 25, x + 34 * d, z - 15, INK);
            p.line(x + j, z - 25, x - 25 * d, z + 14, INK);
        }
        for i in -24..35 {
            let a = x + d * i;
            let b = z - i / 2;
            p.line(a, b - 3, a, b + 2, INK);
            p.line(
                a,
                b - 2,
                a,
                b + 1,
                if i % 9 == 0 { IVORY } else { 0xad392e },
            );
            p.pixel(a, b - 2, 0xe57049);
            if i % 7 == 0 {
                p.line(a, b - 3, a, b - 5, 0x7d312b);
            }
        }
        // A projecting maintenance beam supports the cable sheaves.
        for i in 0..=14 {
            let a = x + d * i;
            let b = z - 25 - i / 2;
            p.rect(a, b - 3, 1, 6, INK);
            p.rect(a, b - 2, 1, 4, 0xb33927);
            p.pixel(a, b - 2, 0xea7854);
        }
        p.line(x + 13 * d, z - 31, x + 34 * d, z - 16, INK);
        p.rect(x - 5, z - 30, 11, 9, INK);
        p.rect(x - 4, z - 29, 9, 7, 0xb33625);
        p.rect(x - 3, z - 28, 5, 3, 0xcc5933);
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
                if j % 4 == 0 {
                    0x737c81
                } else if self.night {
                    0x95a2af
                } else if j < 0 {
                    0xb9d1d8
                } else {
                    0x445566
                },
            );
            p.pixel(a + j, y + 2, if j < 0 { 0xfdf9ec } else { 0xbdbcb8 });
        }
        let hook = x + 26 * d;
        let reach = z + 3 + (self.t % 40).abs_diff(20) as i32 / 3;
        p.line(hook, z - 12, hook, reach, INK);
        p.line(hook + 3, z - 13, hook + 3, reach, INK);
        p.rect(hook - 2, reach, 8, 2, 0xd9972f);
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
                let z = 20 + ((144 - k * k) as f32).sqrt() as i32 * 2 / 3;
                let (x, y) = self.point(direction * j, k, z);
                let c = if self.snow {
                    SNOW
                } else if j == half || j == -half {
                    INK
                } else if j.rem_euclid(17) == 0 {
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
            if self.night { 0xb0b7bb } else { 0xe39b49 },
        );
        self.p.pixel(x, y - h, INK);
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
                    truck.delivery_truck([0xf6f0df, 0xb83e30, 0xbec7cb, 0x3d679c][idx % 4]);
                }
            }
        }
        let mut stacks = Vec::new();
        let columns = n;
        let rows = if port { n + 1 } else { n - 1 };
        for i in 0..columns {
            for j in 0..rows {
                let a = 22 * i - (columns - 1) * 11;
                let b = 14 * j - (rows - 1) * 7 + if port { 8 } else { 15 };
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
                2 + u32::from(hash % 3 == 2) + u32::from(n >= 4 && j == rows - 2)
            } else {
                2 + u32::from(hash % 3 == 1)
            };
            for k in 0..height {
                let c = if port && n >= 4 && k + 1 == height && j >= rows - 2 {
                    [0x48848a, 0x376f63, 0xd5d6d3, 0xe0ddcb, 0xb06134][(i + 2 * j) as usize % 5]
                } else if !port && k + 1 == height && (i + j) % 3 != 0 {
                    [0xab4531, 0x376d63, 0xad5241, 0xd6a543, 0x486e90][((j + 2 * i) as usize) % 5]
                } else {
                    colors[((hash >> 8) as usize + 5 * k as usize) % colors.len()]
                };
                self.at(a, b, k as i32 * 9).container(c);
            }
        }
        if port {
            if n > 2 {
                self.at(-r + 15, 4, 0).yard_mast(43);
                self.at(r - 10, -r / 2, 0).yard_mast(38);
            }
            let count = n.min(3);
            // Leave space for the jib when viewed end-on at the smallest quay.
            let berth = if n == 1 { -2 } else { -r / 3 - 6 };
            for j in 0..count {
                let stride = (r / 3).min(25);
                let inset = if n >= 4 { 7 } else { 0 };
                self.at((2 * j + 1 - count) * stride - inset, berth - inset, 0)
                    .gantry(if n == 1 {
                        47
                    } else {
                        54 + n * 5 + if j == 0 { 15 } else { 0 }
                    });
            }
            if n >= 3 {
                self.at(r - 14, -r + 16, 0).house(10, 10, 29, White, Flat);
                self.at(-r + 21, r / 3, 0).delivery_truck(0xb44432);
            }
        }
        if n > 1 {
            for i in [-1, 1] {
                self.at(i * r / 2, r / 2, if port { 10 } else { 3 })
                    .yard_loader();
                if port && n >= 4 {
                    self.at(i * r / 2, r / 6, 6).yard_loader();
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
                self.at(r - 19, r - 15, 0).house(15, 11, 12, White, Flat);
            } else {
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
                self.at(r - 13, 8, 0).house(9, 13, 11, Steel, Flat);
                if port {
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
                    self.at(-r / 3, r - 10, 0).house(13, 7, 14, White, Flat);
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

    fn concourse(&mut self, n: i32) {
        let r = n * 16 - 3;
        self.diamond(r, 0x979592);
        for j in [-17, -10, -2, 5] {
            let (a, b) = self.point(-r, j, 0);
            let (c, d) = self.point(r, j, 0);
            self.p.line(a, b, c, d, INK);
        }
        let len = 3 * r / 5;
        let radius = (2 * r / 5).min(31);
        self.at(-r / 8, -r / 2, 0)
            .house(len, radius, 21, White, Flat);
        // A barrel-vaulted departure hall. Every longitudinal rib is
        // projected independently so the tracks still align after a turn.

        let side = if self.turn & 1 == 0 { 1 } else { -1 };
        let (x, y) = self.point(-r / 8, -r / 2, 21);
        for j in -len..=len {
            let (a, b) = (x + side * j, y + j / 2);
            for k in -radius..=radius {
                let z = (((radius * radius - k * k) as f32).sqrt() * 0.99) as i32;
                let c = if j % 11 == 0 || k % 9 == 0 {
                    0xb7ccd2
                } else if k < 0 {
                    0xe2ecec
                } else {
                    0xaec3d1
                };
                if j == len {
                    for i in -20..z {
                        let bar = k % 6 == 0 || i % 6 == 0;
                        let lit = self.night && k.rem_euclid(5) < 2;
                        self.p.pixel(
                            a - k * side,
                            b + k / 2 - i,
                            if bar {
                                0xe3eee9
                            } else if lit {
                                LIGHT
                            } else {
                                0x85a9bf
                            },
                        );
                    }
                }
                self.p.pixel(a - k * side, b + k / 2 - z, c);
                self.p.pixel(a - k * side, b + k / 2 - z + 1, c);
            }
        }
        let hall = -r / 2 + radius + 8;
        self.at(-r / 8, hall, 0).house(len - 4, 12, 20, White, Flat);
        // Tall glazed doors face the passenger platforms.
        if matches!(self.turn, 0 | 3) {
            for j in (-len + 6)..len - 5 {
                let (a, b) = self.point(j - r / 8, hall + 12, 0);
                let bar = j.rem_euclid(5) == 0;
                let pane = if self.night && j.rem_euclid(7) < 2 {
                    LIGHT
                } else if self.night {
                    0xa8d0e8
                } else {
                    0x8aafc6
                };
                self.p
                    .rect(a, b - 17, 1, 15, if bar { 0xe6e4dd } else { pane });
                self.p.pixel(a, b - 10, 0x536f85);
                if j.rem_euclid(9) < 4 {
                    self.p.rect(a, b - 17, 1, 2, 0x3a4e60);
                }
            }
        }
        for track in [17, 31, 45] {
            if track >= r - 10 {
                continue;
            }
            for j in -r + 8..r - 9 {
                let (a, b) = self.point(j, track, 0);
                self.p.line(a, b - 9, a, b - 1, 0xe2e3d9);
                self.p.pixel(a, b - 3, 0x4268a3);
                if j % 5 != 0 {
                    self.p.line(
                        a,
                        b - 7,
                        a,
                        b - 5,
                        if self.night && j % 3 == 0 {
                            LIGHT
                        } else {
                            0x385168
                        },
                    );
                }
            }
        }
        self.at(-r + 14, r / 2, 0)
            .house(10, r / 2 - 5, 13, White, Flat);
        for j in (-r + 9..r - 4).step_by(13) {
            self.at(j, r - 7, 0).tree(5);
        }
    }

    pub(super) fn station(&mut self, n: i32, id: &str) {
        let r = n * 16 - 2;
        if id == "hsrStation" && n >= 2 {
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
