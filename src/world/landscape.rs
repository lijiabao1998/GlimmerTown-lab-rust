//! Seasonal ground textures, shoreline details and shallow-water reflections.
use super::*;
use crate::terrain::{self, Detail};
use std::rc::Rc;

pub(super) struct Ground {
    atlas: Vec<Stamp>,
    pub(super) has_water: bool,
    details: Rc<[Detail]>,
    z: f32,
    water_night: f32,
    frozen: bool,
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
#[test]
fn night_water_preserves_transparency_and_daylight() {
    assert_eq!(night_water(0xffffff, 1.), 0xb8b8c6);
    assert_eq!(night_water(KEY, 1.), KEY);
    assert_eq!(night_water(0x3671b6, 0.), 0x3671b6);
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

// T667. A second, local multiply belongs to the water below the
// object pass. Apply to the small atlas once, never to the entire frame.
fn night_water(c: u32, depth: f32) -> u32 {
    if depth <= 0. || c == KEY {
        return c;
    }
    let channel = |shift: u32, dark: f32| {
        let n = ((c >> shift) & 255) as f32;
        ((n * (1. - depth * (1. - dark / 255.))).round() as u32) << shift
    };
    channel(16, 184.) | channel(8, 184.) | channel(0, 198.)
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
        let frozen = sky.season == 3;
        let water_night = if frozen || z < 0.5 {
            0.
        } else {
            sky.night_depth()
        };
        for d in 0..=6 {
            let tint = if frozen {
                0xb6d3dd
            } else {
                mix(0x3671b6, 0x040e24, (d * 18).min(92))
            };
            let mut tile = texture(tint, d * 23, true, false, z);
            if water_night > 0. {
                for c in &mut tile.pixels.rgb {
                    *c = night_water(*c, water_night);
                }
            }
            atlas.push(tile);
        }
        Self {
            atlas,
            water_night,
            frozen,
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

    pub(super) fn draw(&mut self, s: &Scene, p: &mut Canvas, t: Tile, sky: &mut light::Sky) {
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
        if z < 0.5 {
            // At overview scale the water body and sandbanks read as continuous
            // bands. Keep the seasonal colour but omit the subpixel stipple.
            let stamp = &self.atlas[ix - ix % 4];
            let tint = if water {
                0x3772b7
            } else {
                stamp.pixels.rgb[(stamp.y * stamp.pixels.w + stamp.x) as usize]
            };
            diamond(p, x, y, r + 1, tint, 255);
            if detail.feature > 0 && matches!(k, Grass | Hill) {
                ornament(p, t, z, detail.feature, seed);
            }
            return;
        }
        self.atlas[ix].paste(p, x, y, z);
        if water && !self.frozen {
            let wave = ((s.time % 64 + seed % 64) % 64) as i32;
            let u = x + scaled(wave / 4 - 8, z);
            let v = y + scaled((seed % 15) as i32 - 7, z);
            let width = scaled((32 - (32 - wave).abs()) / 8 + 1, z);
            p.rect(
                u - width / 2,
                v,
                width,
                scaled(1, z).max(1),
                night_water(0x86b7d3, self.water_night),
            );
            if wave < 7 {
                p.rect(
                    u + scaled(5, z),
                    v + scaled(2, z),
                    scaled(3, z),
                    1,
                    night_water(0xc2dfe1, self.water_night),
                );
            }
            // T163: offshore decorations use world coordinates and do
            // not consume the city's random stream.
            let world = |salt| spatial(t.i % s.town.n, t.i / s.town.n, salt);
            if z >= 0.75 && k == Water && ix > 12 && (0.06..0.075).contains(&world(921)) {
                let u = x + ((world(924) - 0.5) * 20. * f64::from(z)).round() as i32;
                let v = y + ((world(925) - 0.5) * 8. * f64::from(z)).round() as i32;
                let a = scaled(1, z).max(1);
                let b = scaled(2, z).max(1);
                p.rect(
                    u - b - 1,
                    v + scaled(4, z),
                    2 * b + 2,
                    a,
                    night_water(0x5583aa, self.water_night),
                );
                p.rect(u - a, v - scaled(7, z), 2 * a, scaled(5, z), 0x333940);
                p.rect(u - b, v - scaled(4, z), 2 * b, scaled(7, z), 0xc84538);
                p.rect(u - b, v - scaled(2, z), 2 * b, b, 0xf1e6cc);
                if self.water_night > 0. {
                    sky.buoy(u, v, z);
                }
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
                            night_water(
                                [0xf5edd1, 0x94c9d5, 0x6695c4][d as usize],
                                self.water_night,
                            ),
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
    // Keep the footprint inside the tile. The next pair of foreground
    // diamonds would otherwise cover the planter and the sides of rocks.
    let inset = match kind {
        7 => 7,
        1 | 3 | 6 | 9 => 5,
        2 => 4,
        _ => 2,
    };
    let (x, y) = (t.x, t.y + scaled(16 - inset, z));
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
            rect(-7, -6, 14, 7, 0x303843);
            rect(-4, -9, 10, 7, 0x303843);
            rect(-2, -11, 7, 4, 0x303843);
            rect(-6, -5, 12, 5, 0x636873);
            rect(-3, -8, 8, 6, 0x808993);
            rect(-1, -10, 5, 5, 0x848c98);
            rect(-1, -10, 4, 1, 0xb2b8bb);
            rect(-5, -5, 4, 1, 0x999fa5);
            rect(3, -7, 2, 5, 0x5a6574);
        }
        2 => {
            for i in -3..=3 {
                let h = 12 + (hash(seed ^ (i as u32)) % 8) as i32;
                let x = i * 3;
                rect(x, -h, 2, h, 0x3c3b22);
                rect(x, -h + 1, 1, h - 1, 0xc3ae4b);
                rect(x - 1, -h, 3, 4, 0x2d3821);
                rect(x, -h + 1, 1, 2, 0xb36e31);
            }
        }
        3 => {
            rect(-9, -4, 18, 5, 0x283725);
            for j in -2i32..=2 {
                let x = j * 3;
                let h = 8 - j.abs() + (hash(seed ^ (j as u32)) % 3) as i32;
                rect(x - 2, -h + 1, 5, h - 1, 0x273e2b);
                rect(x - 1, -h, 3, h - 2, 0x32532f);
                rect(x - 1, -h + 1, 3, h - 3, 0x608a36);
                rect(x - 1, -h + 1, 2, 2, 0xa5c45b);
                if j.abs() < 2 {
                    rect(x, -h + 2, 2, 2, if j == 0 { 0xeaaf55 } else { 0xc0da7e });
                }
            }
        }
        7 => {
            rect(-12, -6, 25, 7, 0x403329);
            rect(-11, -5, 23, 5, 0x80563c);
            rect(-11, -5, 23, 1, 0xd09c6d);
            rect(-10, -2, 21, 1, 0xa97549);
            rect(-11, -9, 23, 3, 0x2b4229);
            for j in 0..7 {
                let x = j * 3 - 9;
                let y = -11 - (hash(seed ^ j as u32) % 2) as i32;
                rect(x - 1, y, 3, 5, 0x243420);
                rect(x, y + 2, 1, 3, 0x73ae4e);
                rect(
                    x,
                    y + 1,
                    2,
                    2,
                    [0xeb87a5, 0xf6cf5c, 0xd7c5e9][j as usize % 3],
                );
            }
        }
        4 | 5 => {
            rect(-4, -5, 9, 6, 0x343643);
            rect(-3, -4, 7, 4, 0x6f7484);
            rect(-2, -18, 5, 16, 0x313744);
            rect(-1, -16, 3, 12, 0x93979c);
            rect(-6, -21, 13, 10, 0x343643);
            rect(-5, -20, 11, 8, 0x737b8a);
            rect(-4, -19, 9, 5, 0xdac78b);
            rect(-8, -23, 17, 5, 0x343643);
            rect(-7, -22, 15, 3, 0x838994);
            rect(-6, -26, 13, 4, 0x343643);
            rect(-5, -26, 11, 4, 0x666d7c);
            rect(-3, -29, 7, 4, 0x343643);
            rect(-2, -28, 5, 4, 0x717989);
            rect(-1, -32, 3, 4, 0x404757);
        }
        6 | 9 => {
            rect(-10, -5, 21, 6, 0x303843);
            rect(-9, -4, 19, 4, 0x9ba5af);
            rect(-8, -5, 17, 2, 0x629db8);
            rect(-3, -10, 7, 6, 0x313e52);
            rect(-2, -9, 5, 5, 0x96a4b5);
            rect(-1, -15, 3, 6, 0x325067);
            rect(0, -15, 1, 6, 0x9bddee);
            rect(-2, -13, 5, 2, 0xe0e9ed);
        }
        _ => {
            rect(-2, -21, 5, 21, 0x55391e);
            rect(-1, -15, 2, 14, 0x906739);
            rect(-9, -25, 18, 13, 0x453520);
            rect(-8, -24, 16, 11, 0x9d794b);
            rect(-6, -21, 10, 1, 0x543922);
            rect(-6, -18, 12, 1, 0x543922);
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
