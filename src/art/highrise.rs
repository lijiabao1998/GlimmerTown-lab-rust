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
    // The shallow common plinth leaves room for a promenade at the edges.
    let plinth = if n == 3 { 20 } else { 16 };
    s.house(
        r - 3,
        r - 3,
        plinth,
        if homes { Cream } else { Steel },
        Flat,
    );
    if !homes {
        s.awning(r - 3, r - 3);
    }
    if n == 3 && homes {
        // Leave a narrow planting strip between the flanking wings
        // and the edge of the shared podium.
        let offset = (r - 7) / 2;
        let mut wings = [
            (-offset, -offset, 252),
            (-offset, offset, 189),
            (offset, -offset, 132),
        ];
        wings.sort_by_key(|&(u, v, _)| s.point(u, v, 0).1);
        // Each bridge starts at a wall and ends at the adjacent wall.
        // Its near end gets clipped by the next shaft, even after a turn.
        for (i, (u, v, h)) in wings.into_iter().enumerate() {
            for &(a, b, _) in &wings[..i] {
                let diagonal = a != u && b != v;
                let deck = plinth + if diagonal { 94 } else { 74 };
                let (from, fy) = s.point(a, b, deck);
                let (to, ty) = s.point(u, v, deck);
                let span = (to - from).abs();
                let start = if diagonal { 23 } else { 12 };
                for k in start..span {
                    let x = from + (to - from).signum() * k;
                    let y = fy + (ty - fy) * k / span;
                    // Slender inset glazing between continuous floor plates.
                    s.p.rect(x, y - 3, 1, 7, 0x72483d);
                    s.p.rect(x, y - 2, 1, 5, IVORY);
                    let glass = if night && (k / 4) % 3 == 1 {
                        LIGHT
                    } else {
                        0x684940
                    };
                    if k % 4 != 0 {
                        s.p.rect(x, y - 1, 1, 3, glass);
                    }
                    s.p.pixel(x, y + 1, 0x6e4537);
                }
            }
            let mut wing = s.at(u, v, plinth);
            wing.seed = seed.wrapping_add(3 * (i as u32 + 3));
            wing.slab(12, h, true);
            for (a, b) in [(4, -2), (-5, 0), (1, 5)] {
                let mut roof = wing.at(a, b, h);
                roof.p.rect(roof.x - 1, roof.y - 2, 2, 4, 0x80513e);
                roof.at(0, 0, 3).shrub(2);
            }
        }
    } else if n == 3 {
        // Twin office buildings face a glazed winter garden.
        for (u, v, h) in [(-14, -14, 230), (-14, 19, 153)] {
            let mut wing = s.at(u, v, plinth);
            wing.slab(13, h, false);
            wing.at(0, 0, h).slab(9, 12, false);
            wing.at(3, -3, h + 12).mast(22);
        }
        s.at(17, 0, plinth).house(11, 32, 22, Glass, Hip);
    } else {
        match seed % 4 {
            0 => {
                let mut needle = s.at(0, 0, plinth);
                needle.slab(4, 274, homes);
                needle.at(0, 0, 274).mast(32);
            }
            2 => {
                let mut z = plinth;
                for j in 0..7 {
                    let rad = 20 - 2 * j;
                    let height = 21 + j % 3;
                    s.at(0, 0, z).slab(rad, height, homes);
                    z += height;
                }
                s.at(0, 0, z).house(6, 6, 5, Steel, Hip);
            }
            family => {
                let mut wings = if family == 1 {
                    [(-17, 16, 76), (17, -16, 263), (0, 0, 0)]
                } else {
                    [(-13, 12, 83), (13, -12, 248), (0, 0, 156)]
                };
                wings.sort_by_key(|&(u, v, _)| s.point(u, v, 0).1);
                for (u, v, h) in wings {
                    if h > 0 {
                        let mut wing = s.at(u, v, plinth);
                        wing.slab(if u == 0 { 3 } else { 5 }, h, homes);
                        wing.at(0, 0, h)
                            .diamond(3, if snow { SNOW } else { 0x96836a });
                    }
                }
            }
        }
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
            (true, 0) => (0xffeee5, 0x965e53, 0xb7834d),
            (true, 1) => (0xe5dfcf, 0x756c65, 0xc49a61),
            (true, _) => (0xe6e1d5, 0x9a7164, 0xa67d51),
            (_, 0) => (0x87a6c0, 0x445676, 0x455774),
            (_, 1) => (0x849dab, 0x455d72, 0x536978),
            _ => (0x9db8bc, 0x506f7b, 0x486a73),
        };
        let homes = homes || r <= 5;
        // Start residential floors at the roof parapet. Keep a fixed
        // storey pitch and absorb leftover height in the entrance lobby.
        let residential = homes && r > 6;
        let pitch = if residential { 11 } else { 7 };
        let room_height = if residential && h > 48 { h - 4 } else { h };
        let floors = (room_height / pitch).max(1);
        let lobby = if residential {
            (room_height - floors * pitch).max(0)
        } else {
            0
        };
        let bay = if residential { 7 } else { 6 };
        let bays = (2 * r / bay).max(1);
        let margin = (2 * r - (bays - 1) * bay) / 2;
        let p = &mut self.p;
        for (sign, c) in [(-1, facade.0), (1, facade.1)] {
            let end = x + sign * 2 * r;
            p.poly(&[(x, front), (end, y), (end, roof), (x, front - h)], c);
            p.line(end, y, end, roof, INK);
            p.line(x, front, end, y, INK);
            if lobby >= 4 {
                p.line(x, front - lobby, end, y - lobby, mix(c, INK, 99));
                p.line(x, front - lobby - 1, end, y - lobby - 1, mix(c, IVORY, 88));
            }
            for f in 0..floors {
                let z = lobby + (room_height - lobby) * f / floors;
                let fh = lobby + (room_height - lobby) * (f + 1) / floors - z;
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
                    let u = margin + k * bay;
                    let a = x + u * sign;
                    let b = front - z - u / 2 - 2;
                    // Hash each dwelling separately. A linear sequence makes
                    // bright diagonal stripes across neighbouring floors.
                    let mut hash = self.seed
                        ^ (f as u32).wrapping_mul(0x9e3779b9)
                        ^ ((k * 2 + i32::from(sign > 0)) as u32).wrapping_mul(0x85ebca6b);
                    hash = (hash ^ (hash >> 16)).wrapping_mul(0x7feb352d);
                    hash = (hash ^ (hash >> 15)).wrapping_mul(0x846ca68b);
                    // Light individual rooms, including a narrow frame and
                    // the glow of the reveals on the walls of broad towers.
                    let chance = if r <= 5 {
                        58
                    } else if homes {
                        49
                    } else {
                        33
                    };
                    let lit = self.night && (hash ^ (hash >> 11)) % 100 < chance;
                    if homes {
                        let top = b - fh + 4;
                        let height = if r > 6 { 5 } else { (fh - 2).clamp(4, 5) };
                        let glass = if sign < 0 { 0x273952 } else { 0x313448 };
                        if lit {
                            // The reveal catches spill light. Recess the panes
                            // behind a transom or a partially closed blind.
                            let reveal = mix(c, 0xffd59f, if sign > 0 { 113 } else { 168 });
                            p.rect(
                                a - 2,
                                top - 1,
                                if residential { 5 } else { 4 },
                                height + 2,
                                reveal,
                            );
                            p.rect(a - 1, top, 3, height, LIGHT);
                            let frame = mix(reveal, 0xd79659, 94);
                            p.rect(a, top + 1, 1, height - 2, frame);
                            if hash & 4 == 0 {
                                p.rect(a - 1, top + 2, 3, 1, frame);
                            } else if hash & 8 != 0 {
                                p.rect(a - 1, top, 3, 1, frame);
                            }
                        } else {
                            p.rect(a - 1, top, 3, height, 0x202b44);
                            p.rect(a - 1, top + 1, if r > 6 { 3 } else { 2 }, height - 2, glass);
                            p.pixel(a - 1, top + 1, 0x607082);
                        }
                        p.rect(a - 1, top + height, 3, 1, mix(c, INK, 43));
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
            let y = n * 16 + 405;
            let mut p = Canvas::new(2 * x + 1, y + 16 * n + 9);
            for kind in [Kind::Home, Kind::Shop] {
                for (angle, seed) in (0..4).flat_map(|turn| (0..4).map(move |v| (turn, v))) {
                    p.rgb.fill(key);
                    tower(
                        &mut p, x, y, kind, n as usize, seed, 3, true, 142, angle, false,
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
