//! Seasonal foliage, public spaces and attractions.
use super::*;

impl Plot<'_> {
    fn foliage(&self) -> (u32, u32, u32, u32) {
        let n = self.seed % 7;
        if self.snow {
            return (0x3d5c60, 0x698b8a, 0xb4cacf, SNOW);
        }
        match self.season {
            0 if self.seed.is_multiple_of(43) => (0x764c55, 0xb0767f, 0xeeabb0, 0xffd6ca),
            0 if self.seed % 11 == 3 => (0x415b3a, 0x789566, 0x9eae7a, 0xc7d58f),
            0 if self.seed % 11 == 4 && n < 5 => (0x542f29, 0x913e32, 0xbb5941, 0xd59960),
            0 if self.seed % 11 == 8 && n <= 1 => (0x584130, 0xbd8439, 0xd7b541, 0xf6da7a),
            0 if self.seed % 11 == 9 => (0x38582d, 0x60933b, 0x82b34b, 0xc0d471),
            0 if n < 4 => (0x29452b, 0x3d6831, 0x58853c, 0x93ad61),
            0 => (0x31542e, 0x4a7733, 0x68923e, 0x9eb558),
            2 if n < 3 => (0x674639, 0xae5334, 0xd87531, 0xf3a854),
            2 => (0x6e5432, 0xb58431, 0xd9a33a, 0xf6d067),
            3 => (0x475449, 0x717b65, 0x8d9a82, 0xa8b19d),
            _ if n < 4 => (0x294936, 0x396b3e, 0x578b43, 0x8eba58),
            _ => (0x243e2e, 0x3f7338, 0x64994a, 0x9ac769),
        }
    }

    pub(super) fn shrub(&mut self, r: i32) {
        let (x, y) = (self.x, self.y - r);
        let (shade, leaf, lit, rim) = self.foliage();
        let p = &mut self.p;
        p.ellipse(x, y, r + 1, r, 0x253c2e);
        p.ellipse(x, y, r, r - 1, shade);
        p.ellipse(x - 1, y - 1, r - 1, r - 1, leaf);
        p.ellipse(x - 1, y - 2, r * 2 / 3, r / 2, lit);
        for k in 0..r {
            let n = self.seed.wrapping_add(k as u32).wrapping_mul(0x9e3779b9);
            let dx = (n % r as u32) as i32 - r / 2;
            let dy = ((n >> 16) % r as u32) as i32 - r / 2;
            p.rect(
                x + dx - 1,
                y + dy - 1,
                2,
                1,
                if dy < 0 { rim } else { leaf },
            );
        }
        if self.snow {
            p.ellipse(x - 1, y - r / 2, r * 2 / 3, (r / 3).max(1), SNOW);
        }
    }

    pub(super) fn tree(&mut self, r: i32) {
        let (x, y) = (self.x, self.y);
        let species = self.seed % 11;
        let h = r + 6;
        self.p.rect(x - 3, y - h, 6, h, 0x262a21);
        self.p.rect(x - 2, y - h, 3, h - 1, 0x644530);
        self.p.rect(x - 2, y - h, 1, h - 2, 0x95744c);
        if species < 2 {
            for tier in 0..4 {
                let w = (r - tier * 3).max(3);
                let b = y - r / 2 - tier * r * 2 / 3;
                let top = b - w - r * 2 / 3;
                self.p.poly(
                    &[
                        (x - w, b),
                        (x - w, b - 3),
                        (x, top),
                        (x + w, b - 3),
                        (x + w, b),
                    ],
                    0x142f2c,
                );
                self.p.poly(
                    &[
                        (x - w + 1, b - 1),
                        (x - w + 1, b - 3),
                        (x, top + 2),
                        (x + w - 1, b - 3),
                        (x + w - 1, b - 1),
                    ],
                    0x27503e,
                );
                self.p
                    .poly(&[(x - w + 2, b - 2), (x, top + 2), (x, b - 2)], 0x326044);
                self.p.line(
                    x - w + 2,
                    b - 3,
                    x,
                    top + 2,
                    if self.snow { SNOW } else { 0x487553 },
                );
                self.p.pixel(x + w / 2, b - 3, 0x406551);
            }
            return;
        }
        if self.season == 3 && self.seed % 3 == 2 {
            self.p.line(x, y - h, x - 1, y - 2 * h, 0x674f40);
            for k in 0..5 {
                let a = x + (1 - 2 * (k % 2)) * (r - k);
                let b = y - h - k * 2;
                self.p.line(x, b, a, b - 7, 0x674f40);
                self.p.line(a, b - 7, a, b - 11, 0x674f40);
                if self.snow {
                    self.p.line(x, b - 1, a, b - 8, SNOW);
                }
            }
            return;
        }
        if r < 8 {
            self.at(0, 0, h - 2).shrub(r);
            return;
        }
        let (shade, leaf, lit, rim) = self.foliage();
        let w = match species {
            2 => r + 5,
            3 | 9 => r + 3,
            4 | 8 => r,
            _ => r + 1,
        };
        let height = match species {
            2 => r + 7,
            3 => r + 5,
            4 | 8 => r + 11,
            _ => r + 9,
        };
        let base = y - h + 4;
        // Opaque outer limbs and a forked central stem give the larger
        // canopies a readable junction with the trunk at normal zoom.
        for d in [-1, 1] {
            self.p.line(x, base + 6, x + 6 * d, base - 2, 0x332a25);
            self.p.line(x, base + 5, x + 5 * d, base - 2, 0x785938);
        }
        self.p.rect(x - 3, base, 7, h - 5, 0x332a25);
        self.p.rect(x - 2, base, 3, h - 6, 0x765135);
        self.p.rect(x - 2, base + 2, 1, h - 9, 0x997554);
        for j in 0..height {
            let taper = if j < 3 {
                (3 - j).pow(2) / 2
            } else {
                ((j * 4 - height * 2).max(0)).pow(2) / (height * 7)
            };
            let scallop = if species == 2 || species == 3 {
                0
            } else if j > height / 2 && j % 6 == 2 {
                1
            } else {
                0
            };
            let span = (w - taper - scallop).max(2);
            self.p.rect(x - span, base - j, span * 2 + 1, 1, 0x1e3825);
            if j > 0 && j < height - 1 {
                self.p.rect(
                    x - span + 1,
                    base - j,
                    span * 2 - 1,
                    1,
                    if j < height / 3 { shade } else { leaf },
                );
                if j > height / 3 {
                    let edge = span + ((j / 3) % 3) - 1;
                    self.p
                        .rect(x - span + 2, base - j, edge.min(2 * span - 2), 1, lit);
                    if j > height * 2 / 3 && span > 5 {
                        self.p
                            .rect(x + 1, base - j, (span - 3) / 2, 1, mix(lit, leaf, 100));
                    }
                }
            }
        }
        for k in 0..r {
            let n = self.seed.wrapping_add(k as u32).wrapping_mul(0x9e3779b9);
            let dx = (n % (2 * r - 6) as u32) as i32 - r + 3;
            let dy = ((n >> 16) % (height - 5) as u32) as i32 + 2;
            self.p.rect(
                x + dx,
                base - dy,
                2,
                2,
                if dx < 0 && dy > height / 2 {
                    rim
                } else {
                    shade
                },
            );
        }
        // Broken patches of foliage and spring blossom. The seed determines
        // both colour and location so individual trees never flicker.
        for j in 0..w + 4 {
            let h = self.seed.wrapping_add(j as u32).wrapping_mul(0xa5f75c3d);
            let dx = (h % (2 * w - 8) as u32) as i32 - w + 4;
            let dy = ((h >> 10) % (height - 8) as u32) as i32 + 3;
            let flower = self.season == 0 && !self.snow && (h >> 27) == 0;
            let c = if flower {
                0xfbb1bd
            } else if dy < height / 3 {
                leaf
            } else if dx < 0 {
                rim
            } else {
                lit
            };
            self.p
                .rect(x + dx, base - dy, if flower { 2 } else { 1 }, 2, c);
            if flower {
                self.p.pixel(x + dx + 1, base - dy, 0xffddd2);
            }
        }
        // Bright, broken leaf clusters keep the crown legible at low zoom.
        let spot = if self.snow { SNOW } else { rim };
        for (a, b) in [
            (-w / 2, height * 2 / 3),
            (-w / 4, height - 4),
            (w / 3, height / 2),
        ] {
            self.p.rect(x + a - 1, base - b, 3, 2, spot);
            self.p.pixel(x + a - 2, base - b + 2, lit);
            self.p.pixel(x + a + 3, base - b - 1, spot);
        }
        if species == 2 {
            for dx in (-w + 1..w).step_by(3) {
                let l = 8 + ((dx * dx + 7) % 9);
                self.p.rect(x + dx, base, 2, l, shade);
                self.p.rect(x + dx, base, 1, l - 1, lit);
            }
        }
        if self.snow {
            self.p.ellipse(x, base - height + 2, w * 2 / 3, 2, SNOW);
        }
    }

    fn fountain(&mut self, r: i32) {
        let (x, y) = (self.x, self.y);
        let p = &mut self.p;
        p.ellipse(x, y, r, r / 2, 0x66757a);
        p.ellipse(x, y - 3, r, r / 2, IVORY);
        p.ellipse(
            x,
            y - 3,
            r - 2,
            r / 2 - 1,
            if self.snow { 0xb2dce1 } else { 0x489bab },
        );
        p.rect(x - 2, y - r, 5, r - 2, 0xa5b2ae);
        p.ellipse(x, y - r, r / 2, r / 4, 0xdce5d4);
        if self.snow {
            return;
        }
        for side in [-1, 1] {
            for k in 0..r - 1 {
                let h = y - r - 4 + (k * k * 5 / r - 3 * k) / 2;
                p.pixel(
                    x + k * side,
                    h,
                    if self.night { 0x83e7fa } else { 0xd8fbff },
                );
                if (self.t % 4 + k as u32) % 4 == 1 {
                    p.pixel(x + k * side, h + 1, IVORY);
                }
            }
        }
    }

    pub(super) fn garden(&mut self, size: i32, id: &str) {
        let r = size * 16 - 2;
        self.diamond(r, if self.snow { 0xdce6e7 } else { 0x81a960 });
        for sign in [-1, 1] {
            for j in -2..=2 {
                self.p.line(
                    self.x - r,
                    self.y + sign * r / 2 + j,
                    self.x + r,
                    self.y - sign * r / 2 + j,
                    0xd3bd94,
                );
            }
        }
        let step = if size == 1 { 19 } else { 15 };
        for j in (-r + 5..r).step_by(step) {
            for side in [-1, 1] {
                let center = self.y;
                let mut tree = self.at(j, side * (r - 5), 0);
                tree.seed = tree.seed.wrapping_add((j * 3 + side) as u32);
                if size == 1 && tree.y > center + 1 {
                    continue;
                }
                tree.tree(if size == 1 { 5 } else { 8 });
            }
        }
        match id {
            "cemetery" | "bigCemetery" => {
                for i in (-r + 6..r - 5).step_by(8) {
                    for j in (-r + 8..r - 7).step_by(8) {
                        let (a, b) = self.point(i, j, 0);
                        self.p.rect(a - 2, b - 6, 5, 6, 0x777976);
                        self.p.rect(a - 2, b - 6, 4, 5, 0xcac7b7);
                        self.p.rect(a - 1, b - 4, 2, 1, 0x687073);
                    }
                }
            }
            "ancienttree" => self.tree(15 + size),
            "playground" | "dogpark" | "skatepark" | "glampsite" | "festivalMarket" | "market" => {
                let mut tents = [
                    (-r / 2, -r / 2),
                    (r / 2, -r / 2),
                    (-r / 2, r / 2),
                    (r / 2, r / 2),
                ];
                tents.sort_by_key(|&(a, b)| self.point(a, b, 0).1);
                for (a, b) in tents {
                    let mut s = self.at(a, b, 0);
                    s.house(5, 5, 5, Cream, if a == b { Hip } else { Tile });
                    if id.contains("arket") {
                        s.awning(5, 5);
                    }
                }
            }
            "skyLantern" | "balloonBase" => {
                let (x, y) = (self.x, self.y - 24 - (self.t % 20).abs_diff(10) as i32 / 2);
                self.p.rect(x - 4, y, 8, 6, 0x8b633d);
                for side in [-1, 1] {
                    self.p.line(x + side * 3, y, x + side * 8, y - 12, INK);
                }
                self.p.ellipse(x, y - 22, 15, 18, 0xb8423d);
                self.p.ellipse(x - 2, y - 22, 10, 18, IVORY);
                self.p.ellipse(x - 3, y - 22, 5, 18, 0xe09536);
            }
            "zoo" | "botanical" | "greenhouse" | "constructedWetland" | "detentionBasin"
            | "fishfarm" => {
                self.p.ellipse(self.x, self.y, r, r / 2, 0x458da1);
                if matches!(id, "greenhouse" | "botanical") {
                    self.house(r - 4, r / 2, 12, Glass, Hip);
                } else {
                    self.at(-4, 4, 0).tree(7);
                }
            }
            _ => self.fountain((r / 2).clamp(7, 20)),
        }
    }

    pub(super) fn arena(&mut self, size: i32, id: &str) {
        let r = 16 * size - 3;
        let pool = matches!(
            id,
            "pool" | "waterpark" | "icerink" | "dolphinarium" | "aquarium"
        );
        self.diamond(r, 0xa46b55);
        self.diamond(r - 2, IVORY);
        self.diamond(r - 3, if pool { 0x60b5cf } else { 0x4e975a });
        let (x, y) = (self.x, self.y);
        self.p.line(
            x - r + 3,
            y - (r - 3) / 2,
            x + r - 3,
            y + (r - 3) / 2,
            IVORY,
        );
        if pool {
            for j in [-1, 1] {
                let a = r - 5;
                let (u, v) = self.point(j * a / 2, -a, 0);
                let (s, t) = self.point(j * a / 2, a, 0);
                self.p.line(u, v, s, t, IVORY);
            }
        } else {
            self.p.ellipse(x, y, r / 4, r / 8, IVORY);
            self.p
                .ellipse(x, y, r / 4 - 2, (r / 8 - 1).max(0), 0x4e975a);
        }
        for side in [-1, 1] {
            let (u, v) = self.point(side * (r - 2), 0, 0);
            self.p.rect(u - 1, v - 14, 2, 14, INK);
            self.p.rect(u - 4, v - 16, 8, 4, self.light());
            if size > 1 {
                self.at(0, side * (r - 5), 0)
                    .house(r - 5, 5, 10, White, Slate);
            }
        }
    }

    pub(super) fn wheel(&mut self, size: i32) {
        let r = (14 * size).min(51);
        let (x, y) = (self.x, self.y - r - 8);
        let p = &mut self.p;
        for side in [-1, 1] {
            p.line(x, y, x + side * r / 2, y + r + 6, INK);
            p.line(x + 1, y, x + side * r / 2 + 1, y + r + 6, IVORY);
        }
        let pos = |k: u32| {
            let theta = (k as f32 * std::f32::consts::TAU / 13.0 + self.t as f32 * 0.03)
                .rem_euclid(std::f32::consts::TAU);
            (
                x + (r as f32 * theta.cos() * 0.82) as i32,
                y + (r as f32 * theta.sin()) as i32,
            )
        };
        for k in 0..13 {
            let (a, b) = pos(k);
            let (c, d) = pos((k + 1) % 13);
            p.line(x, y, a, b, 0x99a9ae);
            p.line(a, b, c, d, IVORY);
            p.rect(
                a - 2,
                b,
                5,
                4,
                if self.night {
                    LIGHT
                } else if k % 2 == 0 {
                    0xb44d43
                } else {
                    0x44789d
                },
            );
        }
        p.ellipse(x, y, 3, 3, 0xe48843);
    }
}
