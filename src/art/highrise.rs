//! Merged zone buildings draw once at the centre of their full footprint.
use super::*;

#[allow(clippy::too_many_arguments)]
pub fn tower(
    p: &mut Canvas,
    x: i32,
    y: i32,
    kind: Kind,
    side: usize,
    seed: u32,
    t: u32,
    night: bool,
    day: u32,
    rotation: u8,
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
    let n = side.clamp(2, 3) as i32;
    let r = 16 * n - 3;
    s.diamond(r + 2, 0x858277);
    s.diamond(r, if snow { SNOW } else { 0xc5bba2 });
    let homes = kind == Kind::Home;
    let height = 66 + n * 19 + ((seed >> 8) % 8) as i32 * 6;
    // Common plinth, then side wings and roof gardens in back-to-front order.
    if homes {
        s.house(r - 3, r - 3, 10, Cream, Flat);
        let d = if n == 3 { 19 } else { 12 };
        let b = if n == 3 { 14 } else { 10 };
        let mut blocks = [
            (-d, -d, height),
            (d, -d, height - 32),
            (-d, d, height - 48),
            (d, d, if n == 3 { height - 59 } else { 0 }),
        ];
        blocks.sort_by_key(|&(a, b, _)| s.point(a, b, 0).1);
        for (u, v, h) in blocks {
            let mut wing = s.at(u, v, 10);
            wing.seed = wing.seed.wrapping_add((u * 11 + v) as u32);
            if h > 0 {
                wing.slab(b, h, true);
                wing.at(-3, 2, h).shrub(3);
                wing.at(4, -2, h).shrub(2);
            } else {
                wing.tree(6);
            }
        }
    } else {
        // A retail gallery below a tower with offset glass setbacks.
        s.house(r - 2, r - 3, 14, White, Flat);
        s.awning(r - 2, r - 3);
        let base = if n == 3 { 26 } else { 19 };
        s.at(0, 0, 14).slab(base, height / 2, false);
        let top = height / 2 + 14;
        let dx = if seed & 1 == 0 { 4 } else { -4 };
        s.at(dx, 0, top)
            .slab(base - 5, height - height / 2 - 9, false);
        let z = height + 5;
        s.at(dx, 0, z).house(base - 10, base - 9, 9, Steel, Flat);
        s.at(dx + 1, -3, z + 9).mast(14);
    }
    for (u, v) in [(-r, r), (r, -r), (-r, -r), (r, r)] {
        let (x, y) = s.point(u, v, 0);
        if y >= s.y {
            s.p.ellipse(x, y - 1, 4, 2, 0x566b53);
            s.at(u, v, 0).shrub(3);
        }
    }
}

impl Plot<'_> {
    /// Curtain wall or recessed residential window bays on a square shaft.
    pub(super) fn slab(&mut self, r: i32, h: i32, homes: bool) {
        let (x, y) = (self.x, self.y);
        let front = y + r;
        let roof = y - h;
        let facade = match (homes, self.seed % 3) {
            (true, 0) => (0xf0e7de, 0x926a5c, 0xb89258),
            (true, 1) => (0xe5dfcf, 0x756c65, 0xc49a61),
            (true, _) => (0xe6e1d5, 0x9a7164, 0xa67d51),
            (_, 0) => (0x87a6c0, 0x445676, 0x455774),
            (_, 1) => (0x849dab, 0x455d72, 0x536978),
            _ => (0x9db8bc, 0x506f7b, 0x486a73),
        };
        let floors = (h / if homes { 9 } else { 6 }).max(1);
        let bays = (2 * r / 6).max(2);
        let p = &mut self.p;
        for (sign, c) in [(-1, facade.0), (1, facade.1)] {
            let end = x + sign * 2 * r;
            p.poly(&[(x, front), (end, y), (end, roof), (x, front - h)], c);
            p.line(end, y, end, roof, INK);
            p.line(x, front, end, y, INK);
            for f in 0..floors {
                let z = h * f / floors;
                let fh = h * (f + 1) / floors - z;
                if !homes {
                    p.line(x, front - z, end, y - z, 0x31465f);
                    p.line(
                        x,
                        front - z - 1,
                        end,
                        y - z - 1,
                        if sign < 0 { 0xa3c0cd } else { 0x738da2 },
                    );
                }
                for k in 0..bays {
                    let u = (2 * k + 1) * r / bays;
                    let a = x + u * sign;
                    let b = front - z - u / 2 - 2;
                    let hash = self
                        .seed
                        .wrapping_add((f * 97 + k * 13 + sign * 3) as u32)
                        .wrapping_mul(0x85ebca6b);
                    let lit = self.night && hash >> 29 > 4;
                    if homes {
                        p.rect(a - 1, b - fh + 4, 3, fh - 3, 0x202b44);
                        p.rect(
                            a - 1,
                            b - fh + 5,
                            2,
                            fh - 5,
                            if lit {
                                LIGHT
                            } else if sign < 0 {
                                0x455973
                            } else {
                                0x384462
                            },
                        );
                        p.pixel(a, b, if sign < 0 { 0xd3b7a0 } else { 0xb98f7a });
                    } else {
                        let tint = if lit {
                            LIGHT
                        } else if sign > 0 {
                            0x334860
                        } else if (f + k) % 5 == 0 {
                            0x92b3c7
                        } else {
                            0x618198
                        };
                        for dx in -2..=2 {
                            let v = b - (dx * sign) / 2;
                            p.rect(a + dx, v - fh + 3, 1, fh - 2, tint);
                        }
                    }
                }
            }
        }
        let c = if self.snow { SNOW } else { facade.2 };
        p.poly(
            &[
                (x - r * 2, roof),
                (x, roof - r),
                (x + r * 2, roof),
                (x, roof + r),
            ],
            c,
        );
        for dir in [-1, 1] {
            p.line(x, roof - r, x + 2 * r * dir, roof, INK);
            p.line(x, roof + r, x + 2 * r * dir, roof, mix(c, IVORY, 116));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_towers_fit_their_stamps_and_light_at_night() {
        let key = 0x1000000;
        for n in [2, 3] {
            let x = n * 32 + 8;
            let y = n * 16 + 225;
            let mut p = Canvas::new(2 * x + 1, y + 16 * n + 9);
            for kind in [Kind::Home, Kind::Shop] {
                for angle in 0..4 {
                    p.rgb.fill(key);
                    tower(
                        &mut p, x, y, kind, n as usize, 0x7ff, 3, true, 142, angle, false,
                    );
                    assert!(p.rgb.contains(&LIGHT));
                    assert!(
                        p.rgb
                            .chunks_exact(p.w as usize)
                            .all(|row| row[0] == key && row[row.len() - 1] == key)
                    );
                    assert!(p.rgb[..p.w as usize].iter().all(|&c| c == key));
                }
            }
        }
    }
}
