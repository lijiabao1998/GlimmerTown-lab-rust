//! Shared masonry, copper roofs, sawtooth glazing and storefronts.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Finish {
    Cream,
    Stone,
    Brick,
    Timber,
    Ochre,
    Steel,
    Blue,
    Glass,
    White,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Roof {
    Flat,
    Tile,
    Slate,
    Hip,
    Saw,
    Spire,
}

impl Finish {
    fn colors(self) -> (u32, u32, u32) {
        match self {
            Cream => (0xe8d9bb, 0xb99a86, 0x8f6752),
            Stone => (0xcbbc9f, 0x938778, 0x756457),
            Brick => (0xbc7055, 0x8b4e44, 0x683c36),
            Timber => (0xecddc1, 0xc3a987, 0x65473c),
            Ochre => (0xe0ae71, 0xba7f5f, 0x7d4c3d),
            Steel => (0xacb8b8, 0x7a8996, 0x45546b),
            Blue => (0x82a0ad, 0x4a667d, 0x374e68),
            Glass => (0x75b3bf, 0x527e95, 0x315068),
            White => (0xe7e8dc, 0xaabacc, 0x567385),
        }
    }
}

impl Plot<'_> {
    pub(super) fn house(&mut self, u: i32, v: i32, h: i32, mat: Finish, roof: Roof) {
        let (x, y) = (self.x, self.y);
        let (u, v) = if self.turn & 1 == 1 { (v, u) } else { (u, v) };
        let (lit, shade, trim) = mat.colors();
        let cx = x + u - v;
        let cy = y + (u + v) / 2;
        let tint = self.seed;
        let glass = matches!(mat, Glass | Blue);
        let p = &mut self.p;
        for (dir, width, base) in [(-1, 2 * u, lit), (1, 2 * v, shade)] {
            let end = cx + width * dir;
            let rear = cy - width / 2;
            let front = (self.turn == 0 && dir < 0) || (self.turn == 3 && dir > 0);
            p.poly(
                &[(cx, cy), (end, rear), (end, rear - h), (cx, cy - h)],
                base,
            );
            p.line(cx, cy, end, rear, INK);
            p.line(end, rear, end, rear - h, INK);
            p.line(cx, cy - h + 1, end, rear - h + 1, trim);
            p.line(cx, cy - 1, end, rear - 1, trim);
            let grain = mix(base, trim, 92);
            let bevel = mix(base, IVORY, 104);
            let storeys = (h / 8).max(1);
            let bays = (width / 6).max(1);
            let step = width / bays;
            // Keyed masonry, siding and half-timbered corner posts.
            for j in (2..h - 2).step_by(3) {
                let k = 1 + ((tint.wrapping_add((j * 13) as u32)) % (width - 2) as u32) as i32;
                let c = if j % 2 == 0 { grain } else { bevel };
                p.pixel(cx + k * dir, cy - k / 2 - j, c);
                if k + 2 < width && !glass {
                    p.pixel(cx + (k + 1) * dir, cy - (k + 1) / 2 - j, c);
                }
            }
            for f in 0..storeys {
                let floor = f * h / storeys;
                let ht = (f + 1) * h / storeys - floor;
                if mat == Timber || glass || f % 3 == 2 {
                    p.line(cx, cy - floor - 1, end, rear - floor - 1, trim);
                    p.line(cx, cy - floor - 2, end, rear - floor - 2, bevel);
                }
                for col in 0..bays {
                    let k = (2 * col + 1) * width / (2 * bays);
                    let a = cx + k * dir;
                    let b = cy - k / 2 - floor - 2;
                    let door = f == 0 && front && col == bays / 2;
                    let tall = (ht - 4).clamp(3, 6);
                    if door {
                        p.rect(a - 2, b - tall, 5, tall + 2, trim);
                        p.rect(a - 1, b - tall + 1, 3, tall + 1, INK);
                        p.rect(a - 2, b - tall - 1, 5, 1, IVORY);
                        p.rect(
                            a - 1,
                            b - tall + 1,
                            3,
                            1,
                            if self.night { LIGHT } else { 0x79a4b7 },
                        );
                        p.pixel(a + 1, b - 1, if self.night { LIGHT } else { 0xad8e63 });
                        p.line(a - 2, b + 3 + dir, a + 2, b + 3 - dir, 0xbcb3a6);
                        continue;
                    }
                    let hash = tint
                        .wrapping_add((k * 19 + f * 73 + dir * 7) as u32)
                        .wrapping_mul(0x9e3779b9);
                    let pane = if self.night {
                        match hash >> 29 {
                            0..=4 => 0x34465c,
                            5 | 6 => 0xfbc577,
                            _ => LIGHT,
                        }
                    } else if glass {
                        if hash & 8 == 0 { 0x8acbdb } else { 0x6597ad }
                    } else if dir < 0 {
                        0x557084
                    } else {
                        0x384e66
                    };
                    let r = if glass { (step - 1) / 2 } else { 1 };
                    for dx in -r..=r {
                        let bottom = b - dx * dir / 2;
                        p.line(a + dx, bottom - tall, a + dx, bottom, INK);
                        p.line(a + dx, bottom - tall + 1, a + dx, bottom - 1, pane);
                        p.pixel(a + dx, bottom + 1, bevel);
                        if mat == Timber && dx == 1 {
                            p.line(a + dx + 1, bottom - tall - 2, a + dx + 1, bottom + 1, trim);
                        }
                    }
                    if !glass {
                        p.line(a - 1, b - tall - 1, a + 1, b - tall - 1, bevel);
                        if matches!(mat, Brick | Stone) {
                            p.pixel(a, b - tall - 2, bevel);
                        }
                        p.pixel(
                            a - 1,
                            b - tall + 1,
                            if self.night { pane } else { 0x9ac1cb },
                        );
                    }
                }
            }
        }
        p.line(cx, cy - h, cx, cy - 2, mix(lit, IVORY, 90));
        let z = y - h;
        let (l, b, r, f) = (
            (x - u - v, z + (-u + v).div_euclid(2)),
            (x - u + v, z - (u + v) / 2),
            (x + u + v, z + (u - v).div_euclid(2)),
            (cx, cy - h),
        );
        let snow = self.snow;
        match roof {
            Flat | Saw => {
                let cap = match mat {
                    Steel | Blue | Glass => 0x4d5b6c,
                    Stone | Ochre => 0x776758,
                    White => 0x657480,
                    _ => {
                        if tint & 1 == 0 {
                            0x625447
                        } else {
                            0x545b65
                        }
                    }
                };
                p.poly(&[l, b, r, f], if snow { SNOW } else { cap });
                if !snow && roof == Flat && u > 7 && v > 7 {
                    for d in [-1, 1] {
                        p.line(
                            f.0,
                            f.1 - 3,
                            f.0 + (if d < 0 { 2 * u } else { 2 * v }) * d - d * 4,
                            f.1 - 1 - if d < 0 { u } else { v },
                            mix(cap, IVORY, 42),
                        );
                    }
                }
                p.line(l.0, l.1, b.0, b.1, INK);
                p.line(r.0, r.1, b.0, b.1, INK);
                p.line(l.0, l.1, f.0, f.1, IVORY);
                p.line(f.0, f.1, r.0, r.1, IVORY);
                if roof == Saw {
                    for i in (2..2 * u - 1).step_by(6) {
                        let a = l.0 + i;
                        let b = l.1 + i / 2;
                        p.poly(
                            &[
                                (a, b),
                                (a, b - 5),
                                (a + v * 2, b - v - 5),
                                (a + v * 2 + 4, b - v + 2),
                                (a + 4, b + 2),
                            ],
                            if snow { SNOW } else { 0x506b80 },
                        );
                        p.line(a, b - 5, a + v * 2, b - v - 5, IVORY);
                        p.line(a, b, a, b - 4, INK);
                    }
                } else if u >= 7 && v >= 7 {
                    p.rect(x - 6, z - 4, 6, 5, 0x595652);
                    p.rect(x - 6, z - 4, 6, 1, 0xbcbab8);
                    p.rect(x + 3, z - 1, 2, 4, 0x556579);
                    p.rect(x + 3, z - 1, 2, 1, 0xbcbab8);
                }
            }
            Hip | Spire => {
                let peak = z - if roof == Spire {
                    (u + v) * 2
                } else {
                    (u + v) / 3 + 2
                };
                let (a, c) = if snow {
                    (SNOW, 0xbaceda)
                } else if roof == Hip {
                    (0x638e83, 0x38685e)
                } else {
                    (0x4c6171, 0x394856)
                };
                p.poly(&[l, (x, peak), f], a);
                p.poly(&[r, (x, peak), f], c);
                p.line(l.0, l.1, x, peak, INK);
                p.line(r.0, r.1, x, peak, INK);
                p.line(f.0, f.1, x, peak, 0xb1c3b9);
                p.line(l.0, l.1, f.0, f.1, trim);
                p.line(r.0, r.1, f.0, f.1, trim);
                p.rect(x - 1, peak - 3, 3, 3, 0xc8a45b);
            }
            Tile | Slate => {
                let rise = if self.turn & 1 == 0 { v } else { u };
                let (g, e, s) = if self.turn & 1 == 0 {
                    (r, l, 1)
                } else {
                    (l, r, -1)
                };
                let peak = ((g.0 + f.0) / 2, (g.1 + f.1) / 2 - rise);
                let far = ((e.0 + b.0) / 2, (e.1 + b.1) / 2 - rise);
                let (tile, shadow, cap) = if snow {
                    (SNOW, 0xb9ccd5, 0xffffff)
                } else if roof == Tile {
                    (0xb8583e, 0x8c4638, 0xe58a5a)
                } else {
                    (0x53627a, 0x414e61, 0x8697a3)
                };
                p.poly(&[g, peak, f], if s == 1 { shade } else { lit });
                p.poly(&[far, peak, f, e], tile);
                let span = (f.1 - peak.1).max(1);
                for k in (2..span).step_by(3) {
                    let dx = (f.0 - peak.0) * k / span;
                    p.line(far.0 + dx, far.1 + k, peak.0 + dx, peak.1 + k, shadow);
                    p.pixel(peak.0 + dx - 3 * s, peak.1 + k - 2, cap);
                }
                p.line(g.0, g.1, peak.0, peak.1, INK);
                p.line(f.0, f.1, peak.0, peak.1, cap);
                p.line(peak.0, peak.1, far.0, far.1, cap);
                p.line(f.0, f.1, e.0, e.1, INK);
                if rise >= 7 {
                    p.rect(peak.0 - 1, peak.1 + 4, 3, 3, INK);
                    p.pixel(
                        peak.0,
                        peak.1 + 5,
                        if self.night { LIGHT } else { 0x7191a3 },
                    );
                    let a = (far.0 * 2 + peak.0) / 3;
                    let b = (far.1 * 2 + peak.1) / 3;
                    p.rect(a - 1, b - 6, 4, 8, 0x704439);
                    p.rect(a - 1, b - 6, 2, 7, 0xae6650);
                    p.rect(a - 2, b - 7, 6, 2, INK);
                    p.rect(a - 1, b - 9, 1, 2, trim);
                    p.rect(a + 1, b - 9, 1, 2, trim);
                }
            }
        }
    }

    pub(super) fn awning(&mut self, u: i32, v: i32) {
        let (u, v) = if self.turn & 1 == 1 { (v, u) } else { (u, v) };
        let (x, y) = (self.x + u - v, self.y + (u + v) / 2);
        let stripe = [0xbe473b, 0x217e76, 0x436598, 0xd69533][self.seed as usize % 4];
        for (dir, width) in [(-1, 2 * u), (1, 2 * v)] {
            if (dir == 1 && self.turn == 0) || (dir < 0 && self.turn == 2) {
                continue;
            }
            for i in 1..width {
                let (a, b) = (x + dir * i, y - i / 2);
                let pane = if i % 6 == 0 {
                    INK
                } else if self.night {
                    LIGHT
                } else {
                    0x466679
                };
                self.p.line(a, b - 6, a, b - 2, pane);
                self.p
                    .line(a, b - 10, a, b - 7, if i % 6 < 3 { stripe } else { IVORY });
                self.p.pixel(a, b - 6, 0x703e41);
            }
        }
    }

    pub(super) fn sign(&mut self, variant: u32) {
        let (x, y) = (self.x, self.y);
        let light = self.light();
        let p = &mut self.p;
        for a in [-6, 6] {
            p.rect(x + a, y - 8, 1, 9, INK);
        }
        p.rect(x - 10, y - 13, 21, 10, INK);
        p.rect(
            x - 9,
            y - 12,
            19,
            8,
            [0xc34c40, 0x28867d, 0x446190, 0x80445e, 0xce7336][variant as usize % 5],
        );
        // Hand-lettered 3x5 shop signs.
        let glyphs = match variant % 5 {
            0 => [0x79cf, 0x5bed, 0x7b6f, 0x7be4], // SHOP
            1 => [0x7927, 0x2bed, 0x79a4, 0x79e7],
            2 => [0x7be4, 0x2bed, 0x6bad, 0x5bad],
            3 => [0x6bae, 0x7b6f, 0x7b6f, 0x5bad],
            _ => [0x79e7, 0x2bed, 0x7492, 0x79cf],
        };
        for (i, glyph) in glyphs.into_iter().enumerate() {
            for k in 0..15 {
                if glyph & (1 << (14 - k)) != 0 {
                    p.pixel(x - 7 + i as i32 * 4 + k % 3, y - 11 + k / 3, light);
                }
            }
        }
    }
}
