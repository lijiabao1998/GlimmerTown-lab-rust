//! Seasonal ground textures, shoreline details and shallow-water reflections.
use super::*;
use crate::terrain::{self, Detail};
use std::rc::Rc;

pub(super) struct Ground {
    atlas: Vec<Stamp>,
    pub(super) has_water: bool,
    details: Rc<[Detail]>,
    z: f32,
    snow: bool,
}
pub(super) fn spatial(x: usize, y: usize, salt: u32) -> f64 {
    let h = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(2246822519));
    let a = (h ^ (h >> 15)).wrapping_mul(2246822519);
    let b = (a ^ (a >> 13)).wrapping_mul(3266489917);
    f64::from(b ^ (b >> 16)) / 4294967296.
}
fn high(c: Cell) -> bool {
    c.kind == Hill || c.kind == Tree && c.level == 1
}
fn wet(s: &Scene, i: usize) -> bool {
    let k = s.town.cells[i].kind;
    k == Water || k.is_road() && s.town.under(i).kind == Water
}
fn depth(s: &Scene, t: Tile) -> usize {
    for r in 1i32..=5 {
        for dy in -r..=r {
            let span = if dy.abs() == r { 1 } else { (2 * r) as usize };
            for dx in (-r..=r).step_by(span) {
                if let Some(i) = s.view.index(t.u + dx, t.v + dy)
                    && !wet(s, i)
                {
                    return r as usize;
                }
            }
        }
    }
    6
}
/// Only the two *front* perimeter edges expose a soil profile. This is
/// drawn before the whole tile pass so a neighbouring diamond always owns
/// its interior, including in rotated views and at fractional zoom.
pub(super) fn perimeter(s: &Scene, p: &mut Canvas, tiles: &[Tile]) {
    let z = s.view.zoom;
    let end = s.view.n as i32 - 1;
    let r = scaled(32, z);
    let depth = scaled(27, z);
    let clip = scaled(40, z);
    for &t in tiles {
        if (t.u != end && t.v != end) || t.y < -clip || t.y >= p.h || t.x < -r - 1 || t.x > p.w + r
        {
            continue;
        }
        for (visible, sign) in [(t.u == end, 1), (t.v == end, -1)] {
            if !visible {
                continue;
            }
            // Include a one-pixel overlap at the next tile's rounded endpoint.
            for dx in 0..=r + 1 {
                let x = t.x + dx * sign;
                if !(0..p.w).contains(&x) {
                    continue;
                }
                let y = t.y + (r - dx).max(0) / 2;
                let floor = (y + depth).min(t.y + clip);
                let column = (dx as f32 / z) as u32;
                let grain = hash(s.seed(t.i) ^ column);
                let soil = if sign > 0 { 0x66482e } else { 0x755334 };
                let body = mix(soil, 0x48301e, grain % 29);
                p.rect(x, y - 1, 1, floor - y + 1, body);
                p.rect(x, y, 1, scaled(2, z).max(1), 0x89633d);
                for k in [8, 17] {
                    let v = y + scaled(k, z);
                    if v < floor {
                        p.rect(x, v, 1, scaled(1, z).max(1), 0x533b26);
                    }
                }
                for k in 0..5 {
                    let v = y + scaled(3 + (hash(grain ^ k) % 21) as i32, z);
                    if v < floor {
                        p.rect(x, v, 1, scaled(1, z).max(1), 0x563d27);
                    }
                }
                let dark = scaled(3, z).max(1);
                p.rect(x, floor - dark, 1, dark, 0x463321);
            }
        }
    }
}

fn texture(c: u32, seed: u32, water: bool, grass: bool, z: f32) -> Stamp {
    let mut tile = Stamp::new(1, 4);
    tile.reset();
    let (x, y) = (tile.x, tile.y);
    let p = &mut tile.pixels;
    // Rounded centres and nearest-neighbour sampling can disagree by a
    // source pixel along both axes. A one-row overlap closes the diagonal
    // seam at fractional zoom without changing exact integer projections.
    let r = if z < 0.5 {
        36
    } else if z.fract() != 0. {
        34
    } else {
        32
    };
    diamond(p, x, y, r, c, 255);
    for k in 0..120 {
        let n = hash(seed + k);
        let dy = ((n >> 16) % 29) as i32 - 14;
        let room = 29 - 2 * dy.abs();
        let dx = ((n >> 1) % (2 * room + 1) as u32) as i32 - room;
        let a = if water {
            if n % 7 == 1 { 72 } else { 23 }
        } else {
            12 + n % 20
        };
        let tone = mix(c, if n & 1 == 1 { 0xf4fff2 } else { 0x32402a }, a);
        p.rect(x + dx, y + dy, if n % 11 < 3 { 3 } else { 1 }, 1, tone);
    }
    if grass {
        for j in 0..4 {
            let n = hash(seed + j + 121);
            let (u, v) = (x + (n % 24) as i32 - 12, y + ((n >> 9) % 14) as i32 - 7);
            let stalk = mix(c, 0x203b22, 113);
            p.line(u, v, u, v - 2, stalk);
            p.line(u + 2, v, u + 2, v - 1, stalk);
            p.pixel(u - 2, v - 1, stalk);
            if n % 4 == 2 {
                p.rect(u, v - 3, 2, 1, if j % 2 == 1 { 0xe3a4bc } else { 0xf5d187 });
            }
        }
        let u = x + (seed % 29) as i32 - 14;
        p.rect(u, y + 1, 3, 1, 0x71846c);
        p.rect(u + 1, y, 2, 1, 0xa2a694);
    }
    tile
}

impl Ground {
    pub(super) fn new(s: &Scene, sky: &light::Sky) -> Self {
        let z = s.view.zoom;
        let mut palette = match sky.season {
            0 => [0x7ab559, 0x8aba58, 0xd9c689],
            1 => [0x69a14b, 0x729648, 0xe1c985],
            2 => [0xa0aa55, 0xada252, 0xd9c18c],
            _ => [0x929c72, 0x869371, 0xcdbe99],
        };
        if sky.snow {
            palette = [0xe8eef2, 0xdce5e7, 0xe4dac6];
        }
        let mut atlas = Vec::new();
        for (j, c) in palette.into_iter().enumerate() {
            for k in 0..4 {
                let tone = mix(
                    c,
                    if k < 2 { 0x416c34 } else { 0xc7dd6a },
                    [0, 14, 8, 18][k],
                );
                atlas.push(texture(
                    tone,
                    ((j * 4 + k) * 313) as u32,
                    false,
                    j < 2 && !sky.snow,
                    z,
                ));
            }
        }
        for d in 0..=6 {
            atlas.push(texture(
                mix(0x3671b6, 0x173971, (d * 18).min(92)),
                d * 23,
                true,
                false,
                z,
            ));
        }
        Self {
            atlas,
            has_water: false,
            details: terrain::details(s.town.n, s.town.seed),
            z,
            snow: sky.snow,
        }
    }

    // Terrain chooses a family, then 90% of trees share the dominant
    // species of their 10x10 grove. Keep ornamental species as individuals.
    pub(super) fn tree_seed(&self, s: &Scene, i: usize, seed: u32) -> u32 {
        const PLAIN: &[u8] = &[1, 2, 4, 5, 6, 8, 10, 11, 16, 17, 18, 19, 20];
        let n = s.town.n;
        let (x, y) = (i % n, i / n);
        let (mut water, mut sand, mut street) = (false, false, false);
        for v in y.saturating_sub(1)..=(y + 1).min(n - 1) {
            for u in x.saturating_sub(1)..=(x + 1).min(n - 1) {
                let c = s.town.cells[v * n + u];
                water |= c.kind == Water;
                sand |= c.kind == Grass && c.level == 1;
                street |= c.kind.is_road();
            }
        }
        let family: &[u8] = if water {
            &[7, 15]
        } else if sand {
            &[9, 21]
        } else if high(s.town.cells[i]) {
            &[3, 12, 13, 14]
        } else {
            PLAIN
        };
        let d = self.details.get(i).map_or(0, |v| v.tree.saturating_sub(1));
        let group = spatial(x / 10, y / 10, 5983);
        let mut species = if spatial(x, y, 5984) < 0.9 {
            let main = family[(group * family.len() as f64) as usize];
            if matches!(main, 8 | 10 | 20) {
                [1, 2, 4, 5, 6, 11, 16, 17, 18, 19][(group * 10.) as usize]
            } else {
                main
            }
        } else {
            family[d as usize % family.len()]
        };
        if s.town.season() == 3 && matches!(species, 9 | 18..=21) {
            let hardy: &[u8] = if sand { &[3, 13] } else { &PLAIN[..10] };
            species = hardy[(spatial(x / 10, y / 10, 5986) * hardy.len() as f64) as usize];
        }
        let form = match species {
            3 | 14 => 0,
            13 => 1,
            7 | 19 => 2,
            9 | 12 | 21 => 3,
            4 | 5 | 20 => 4,
            _ => 5 + u32::from(species) % 6,
        };
        let mut result = (seed / 1024) * 1024;
        result = result / 11 * 11 + form;
        let pink = s.town.season() == 0 && (species == 8 || street);
        while result.is_multiple_of(43) != pink {
            result += 11;
        }
        result
    }

    pub(super) fn draw(&mut self, s: &Scene, p: &mut Canvas, t: Tile) {
        let (x, y, z) = (t.x, t.y, self.z);
        let c = s.town.cells[t.i];
        let k = c.kind;
        let seed = s.seed(t.i);
        let detail = self.details.get(t.i).copied().unwrap_or(Detail {
            texture: (seed % 4) as u8,
            tree: 0,
            feature: 0,
        });
        let r = scaled(32, z);
        let water = wet(s, t.i);
        let adjacent = s.near(t);
        let sand = k == Grass && c.level == 1;
        let hill = high(c);
        let ix = if water {
            self.has_water = true;
            12 + if adjacent.iter().flatten().any(|&i| !wet(s, i)) {
                0
            } else {
                depth(s, t)
            }
        } else {
            (if sand {
                8
            } else if hill {
                4
            } else {
                0
            }) + detail.texture as usize
        };
        self.atlas[ix].paste(p, x, y, z);
        if water {
            let wave = ((s.time % 64 + seed % 64) % 64) as i32;
            let u = x + scaled(wave / 4 - 8, z);
            let v = y + scaled((seed % 15) as i32 - 7, z);
            let width = scaled((32 - (32 - wave).abs()) / 8 + 1, z);
            p.rect(u - width / 2, v, width, scaled(1, z).max(1), 0x86b7d3);
            if wave < 7 {
                p.rect(
                    u + scaled(5, z),
                    v + scaled(2, z),
                    scaled(3, z),
                    1,
                    0xc2dfe1,
                );
            }
            if ix >= 14 && seed % 61 == 1 {
                p.rect(
                    x,
                    y - scaled(6, z),
                    scaled(3, z).max(1),
                    scaled(6, z).max(1),
                    0xcc4346,
                );
                p.rect(
                    x,
                    y - scaled(5, z),
                    scaled(2, z).max(1),
                    scaled(2, z).max(1),
                    0xfffaf4,
                );
            }
        } else if zone(k) && c.level == 0 {
            diamond(p, x, y, r, tint(k), 139);
            border(p, x, y, r - 1, tint(k));
            p.line(x - r / 3, y, x, y - r / 6, 0xf8eed1);
            p.line(x, y - r / 6, x + r / 3, y, 0xf8eed1);
        } else if matches!(k, Power | Tower | Factory | Office)
            || matches!(k,Project(i) if !matches!(catalog::get(i).class,Class::Park|Class::Decor|Class::Road))
        {
            diamond(p, x, y, r, 0x958a78, 133);
        }
        if (sand || hill || water) && z >= 0.35 {
            for (j, cell) in adjacent.into_iter().enumerate() {
                let Some(i) = cell else { continue };
                let (a, b) = [(1, 1), (-1, 1), (-1, -1), (1, -1)][j];
                let (ax, ay, bx, by) = (x + a * r, y, x, y + b * r / 2);
                if water && !wet(s, i) {
                    for d in [0, 1, 2] {
                        p.line(
                            ax,
                            ay - scaled(d, z) * b,
                            bx,
                            by - scaled(d, z) * b,
                            [0xf5edd1, 0x94c9d5, 0x6695c4][d as usize],
                        );
                    }
                } else if sand && wet(s, i) {
                    p.line(ax, ay, bx, by, 0xa68e66);
                    p.line(ax, ay - b, bx, by - b, 0xeed6a4);
                } else if hill && !high(s.town.cells[i]) {
                    p.line(ax, ay, bx, by, if self.snow { 0x8c9fa7 } else { 0x465e2e });
                    p.line(
                        ax,
                        ay - b,
                        bx,
                        by - b,
                        if self.snow { 0xb0bfc7 } else { 0x658040 },
                    );
                }
            }
        }
        if matches!(k, Grass | Hill) && detail.feature > 0 && z >= 0.45 {
            ornament(p, t, z, detail.feature, seed);
        }
    }
    pub(super) fn reflect(
        &self,
        s: &Scene,
        p: &mut Canvas,
        stamp: &Stamp,
        x: i32,
        y: i32,
        sz: i32,
    ) {
        let z = self.z;
        if z < 0.65 || y >= p.h {
            return;
        }
        let range = scaled(32 * sz, z);
        let mut water = false;
        for u in [-range / 2, 0, range / 2] {
            let (xx, yy) = (
                x + u + W / 2 - p.w / 2,
                y + scaled(16 * sz + 7, z) + H / 2 - p.h / 2,
            );
            if s.view.pick(xx, yy).is_some_and(|i| wet(s, i)) {
                water = true;
                break;
            }
        }
        if !water {
            return;
        }
        let rows = scaled(48, z);
        let src = &stamp.pixels;
        for dy in 0..rows {
            let v = y + scaled(16 * sz, z) + dy;
            if v < 0 || v >= p.h || dy % 4 == 3 {
                continue;
            }
            let jitter = ((s.time as i32 / 2 + dy * 3) % 5) - 2;
            let sy = stamp.y - (dy as f32 * 1.7 / z) as i32;
            if sy < 0 {
                break;
            }
            for dx in -range..=range {
                let u = x + dx;
                if !(0..p.w).contains(&u) {
                    continue;
                }
                let d = p.rgb[(v * p.w + u) as usize];
                if (d & 255) <= ((d >> 8) & 255) + 18 || (d >> 16) >= 100 {
                    continue;
                }
                let sx = stamp.x + (dx as f32 / z) as i32 + jitter;
                let c = src.rgb[(sy * src.w + sx) as usize];
                if c != KEY {
                    blend(p, u, v, c, (74 - 65 * dy / rows) as u32);
                }
            }
        }
    }
}

fn ornament(p: &mut Canvas, t: Tile, z: f32, kind: u8, seed: u32) {
    let (x, y) = (t.x, t.y + scaled(16, z));
    let mut rect = |u: i32, v: i32, w: i32, h: i32, c: u32| {
        p.rect(
            x + scaled(u, z),
            y + scaled(v, z),
            scaled(w, z).max(1),
            scaled(h, z).max(1),
            c,
        )
    };
    match kind {
        1 => {
            rect(-6, -6, 13, 7, 0x3c4946);
            rect(-5, -5, 11, 5, 0x737f7f);
            rect(-2, -10, 7, 6, 0x444b53);
            rect(-1, -9, 5, 5, 0x8d9694);
            rect(-1, -9, 3, 2, 0xb9c1b3);
        }
        2 => {
            for k in -4..=4 {
                let h = 9 + (hash(seed ^ (k as u32)) % 9) as i32;
                rect(k * 2, -h, 2, h, 0x383c1d);
                rect(k * 2, -h + 1, 1, h - 1, 0xb3a64d);
            }
        }
        3 => {
            for u in -2..=2 {
                let h = 3 + (hash(seed ^ (u as u32)) % 5) as i32;
                rect(u * 3, -h, 3, h, 0x365734);
                rect(
                    u * 3,
                    -h - 1,
                    2,
                    2,
                    if u == 1 { 0xf7e18b } else { 0xaad771 },
                );
            }
        }
        7 => {
            rect(-11, -5, 23, 6, 0x523c31);
            rect(-10, -4, 21, 4, 0xbb8463);
            for k in 0..6 {
                rect(
                    -9 + k * 3,
                    -7,
                    2,
                    2,
                    [0xf39497, 0xffe7b6, 0xe7ab41][k as usize % 3],
                );
            }
        }
        4 | 5 => {
            rect(-2, -21, 5, 21, 0x454c53);
            rect(-1, -18, 3, 17, 0x919691);
            rect(-5, -21, 11, 8, 0x636970);
            rect(-4, -20, 9, 6, 0xe1d4a0);
            rect(-7, -23, 15, 3, 0x353c4a);
            rect(-4, -25, 9, 3, 0x5e6773);
            rect(-2, -29, 5, 4, 0x545c68);
        }
        6 | 9 => {
            rect(-9, -3, 19, 4, 0x525e63);
            rect(-8, -4, 17, 3, 0x9db5bd);
            rect(-7, -4, 15, 2, 0x5b99b1);
            rect(-2, -10, 5, 6, 0xa8b9b5);
            rect(0, -14, 1, 5, 0xe4f0e7);
            rect(-3, -12, 7, 1, 0xdaece9);
        }
        _ => {
            rect(-2, -21, 5, 21, 0x55391e);
            rect(-9, -23, 18, 12, 0x453520);
            rect(-8, -22, 16, 10, 0x9d794b);
            rect(-6, -20, 10, 1, 0x543922);
            rect(-6, -17, 12, 1, 0x543922);
        }
    }
}

// Hulls move in world space. Each mooring searches a short channel of
// connected water; a road over water is navigable but a new bank stops it.
pub(super) fn navigate(s: &Scene, p: &mut Canvas, tiles: &[Tile]) {
    if s.stats.pop == 0 {
        return;
    }
    let z = s.view.zoom;
    for &t in tiles {
        let seed = s.seed(t.i);
        if !seed.is_multiple_of(173) || s.town.cells[t.i].kind != Water {
            continue;
        }
        let mut reach = (0, 0, 0, 0);
        for (du, dv) in [
            DIRS[usize::from(s.view.turn % 2)],
            DIRS[1 - usize::from(s.view.turn % 2)],
        ] {
            let run = |sign: i32| {
                (1..=8)
                    .take_while(|&d| {
                        s.view
                            .index(t.u + sign * du * d, t.v + sign * dv * d)
                            .is_some_and(|i| wet(s, i))
                    })
                    .count() as i32
            };
            let (start, end) = (run(-1), run(1));
            if start + end > reach.0 + reach.1 {
                reach = (start, end, du, dv);
            }
        }
        let (start, end, du, dv) = reach;
        if start + end < 3 {
            continue;
        }
        let phase = s.time as f32 * 0.022 + (seed % 360) as f32;
        let position = (0.5 + phase.sin() * 0.5) * (start + end) as f32 - start as f32;
        let dir = if phase.cos() < 0. { -1 } else { 1 };
        let x = t.x + (position * (du - dv) as f32 * 32. * z).round() as i32;
        let y = t.y + (position * 16. * z).round() as i32;
        let pt = |u, v| (x + scaled(u, z), y + scaled(v, z));
        if z >= 0.5 {
            for j in 0..5 {
                let tail = (s.time % 5) as i32 + 4 * j;
                let (u, v) = pt(-(du - dv) * dir * tail, -dir * tail / 2 + 2);
                p.rect(
                    u,
                    v,
                    scaled(4, z),
                    1,
                    mix(0xcfe6ef, 0x326cab, j as u32 * 41),
                );
            }
        }
        if s.stats.export > 0 && seed & 1 == 0 {
            p.poly(&[pt(-18, -2), pt(18, -2), pt(12, 4), pt(-12, 4)], 0x583834);
            p.rect(
                x - scaled(16, z),
                y - scaled(4, z),
                scaled(32, z),
                scaled(3, z),
                0x2b4457,
            );
            for j in 0..4 {
                let (u, v) = pt(-12 + j * 6, -9);
                p.rect(
                    u,
                    v,
                    scaled(5, z),
                    scaled(5, z),
                    [0xbd5c47, 0xe1bd54, 0x859293, 0x71a399][j as usize],
                );
            }
            let (u, v) = pt(-15, -13);
            p.rect(u, v, scaled(6, z), scaled(10, z), 0xe3e0d2);
            p.rect(
                u,
                v + scaled(1, z),
                scaled(5, z),
                scaled(2, z).max(1),
                0x32536a,
            );
        } else {
            p.poly(&[pt(-9, -1), pt(9, -1), pt(5, 3), pt(-6, 3)], 0x67413a);
            p.poly(&[pt(-1, -3), pt(-1, -15), pt(-8, -3)], 0xf6e2b8);
            p.poly(&[pt(1, -3), pt(1, -12), pt(6, -3)], 0xce7260);
            p.rect(
                x,
                y - scaled(16, z),
                scaled(1, z).max(1),
                scaled(16, z),
                0x523d31,
            );
        }
    }
}
