//! The camera is fixed to the viewport, not a texture the size of the world.
//! All turns use the same screen-space diamond and its exact inverse.
use crate::{
    canvas::{Canvas, H, W, mix},
    catalog::{self, Class},
    life::Life,
    sim::{
        Cell,
        Kind::{self, *},
        Stats, Town,
    },
};
pub(crate) mod blocks;
mod landscape;
mod light;
mod rescue;
mod street;

const STOPS: [f32; 11] = [0.25, 0.35, 0.5, 0.7, 1., 1.4, 2., 2.8, 4., 5.6, 8.];
const KEY: u32 = 0x1000000;
const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub zoom: f32,
    pub turn: u8,
    pub pan: (i32, i32),
    pub n: usize,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.5,
            turn: 0,
            pan: (0, 0),
            n: crate::sim::N,
        }
    }
}

fn rotate(x: i32, y: i32, n: i32, r: u8) -> (i32, i32) {
    match r & 3 {
        0 => (x, y),
        1 => (n - 1 - y, x),
        2 => (n - 1 - x, n - 1 - y),
        _ => (y, n - 1 - x),
    }
}
impl View {
    fn at(&self, u: i32, v: i32, w: i32, h: i32) -> (i32, i32) {
        (
            w / 2 + self.pan.0 + scaled(32 * (u - v), self.zoom),
            h / 2 + self.pan.1 + scaled(16 * (u + v + 1 - self.n as i32), self.zoom),
        )
    }
    fn coords(&self, i: usize) -> (i32, i32) {
        rotate(
            (i % self.n) as i32,
            (i / self.n) as i32,
            self.n as i32,
            self.turn,
        )
    }
    pub fn point(&self, i: usize) -> (i32, i32) {
        let (u, v) = self.coords(i);
        self.at(u, v, W, H)
    }
    fn index(&self, u: i32, v: i32) -> Option<usize> {
        let n = self.n as i32;
        if !(0..n).contains(&u) || !(0..n).contains(&v) {
            return None;
        }
        let (x, y) = rotate(u, v, n, 4 - (self.turn & 3));
        Some(y as usize * self.n + x as usize)
    }
    pub fn pick(&self, x: i32, y: i32) -> Option<usize> {
        let dx = (x - W / 2 - self.pan.0) as f32 / (32. * self.zoom);
        let dy = (y - H / 2 - self.pan.1) as f32 / (16. * self.zoom) + self.n as f32;
        let (u, v) = ((dy + dx) * 0.5, (dy - dx) * 0.5);
        // A rotation reads the viewport centre. A focus point is a diamond
        // vertex and may have rounded to the previous tile at fractional zoom.
        if x == W / 2
            && y == H / 2
            && let Some(i) = self.index(u.round() as i32, v.round() as i32)
        {
            let mut aligned = *self;
            aligned.center_on(i);
            if self.pan == aligned.pan {
                return Some(i);
            }
        }
        self.index(u.floor() as i32, v.floor() as i32)
    }
    pub fn center_on(&mut self, i: usize) {
        if i >= self.n * self.n {
            return;
        }
        let (u, v) = self.coords(i);
        self.pan = (
            scaled(32 * (v - u), self.zoom),
            scaled(16 * (self.n as i32 - u - v), self.zoom),
        );
    }
    pub fn shift(&mut self, dx: i32, dy: i32) {
        let r = scaled(self.n as i32 * 32, self.zoom);
        let x = (self.pan.0 + dx).clamp(-r, r);
        let y = (self.pan.1 + dy).clamp(-r / 2, r / 2);
        // The pan domain is a diamond too. A small margin lets the player
        // position an outer corner without ever losing the whole map.
        let factor = (r + 128) as f32 / (x.abs() + 2 * y.abs()).max(1) as f32;
        self.pan = (scaled(x, factor.min(1.)), scaled(y, factor.min(1.)));
    }
    pub fn zoom_by(&mut self, d: i32, x: i32, y: i32) {
        let before = self.zoom;
        for _ in 0..d.unsigned_abs().min(STOPS.len() as u32) {
            self.zoom = if d > 0 {
                STOPS.into_iter().find(|&z| z > self.zoom).unwrap_or(8.)
            } else {
                STOPS
                    .into_iter()
                    .rev()
                    .find(|&z| z < self.zoom)
                    .unwrap_or(0.25)
            };
        }
        let ratio = self.zoom / before;
        self.shift(
            scaled(x - W / 2 - self.pan.0, 1. - ratio),
            scaled(y - H / 2 - self.pan.1, 1. - ratio),
        );
    }
    /// Clip scanlines in diagonal coordinates before ever touching the town.
    fn visible(&self, w: i32, h: i32, margin: i32) -> Vec<Tile> {
        let n = self.n as i32;
        let (x, y) = (w / 2 + self.pan.0, h / 2 + self.pan.1);
        let uv = |v: i32| (v as f32 / (16. * self.zoom)).floor() as i32 + n - 1;
        let diff = |v: i32| (v as f32 / (32. * self.zoom)).floor() as i32;
        let left = diff(-x) - margin;
        let right = diff(w - x) + margin + 1;
        let mut tiles = Vec::new();
        for d in (uv(-y) - margin).max(0)..=(uv(h - y) + margin + 21).min(2 * n - 2) {
            let lo = (d - n + 1).max(0).max((d + left).div_euclid(2));
            let hi = d.min(n - 1).min((d + right).div_euclid(2));
            for u in (lo..=hi).rev() {
                let v = d - u;
                let (x, y) = self.at(u, v, w, h);
                tiles.push(Tile {
                    u,
                    v,
                    x,
                    y,
                    i: self.index(u, v).unwrap(),
                });
            }
        }
        tiles
    }
}

#[derive(Clone, Copy)]
struct Tile {
    u: i32,
    v: i32,
    x: i32,
    y: i32,
    i: usize,
}

pub fn tint(k: Kind) -> u32 {
    match k {
        Home => 0x6ad07a,
        Shop => 0x5aa0e8,
        Factory => 0xe8b44a,
        Office => 0x63baca,
        Power => 0xff8a3a,
        Tower => 0x57c8ec,
        Park | Tree => 0x2fa15a,
        Grass | Land | Fill => 0x7ab353,
        Water | Dig => 0x3667a5,
        Hill | Raise => 0x7b9f41,
        Clear => 0xff7064,
        Road => 0x96a5b2,
        Project(id) => match catalog::get(id).class {
            Class::Road => 0x96a5b2,
            Class::Utility => 0xc4c5e3,
            Class::Transit => 0x6ad8d8,
            Class::Power => 0xff8a3a,
            Class::Water => 0x57c8ec,
            Class::Health => 0xff7ec0,
            Class::Safety => 0xe05252,
            Class::Education => 0xa88ae0,
            Class::Waste => 0x8a9aa8,
            Class::Park => 0x2fa15a,
            Class::Tourism => 0xffd45f,
            Class::Food => 0xb9d64a,
            Class::Industry => 0xe8b44a,
            Class::Commerce => 0x5aa0e8,
            Class::Housing => 0x6ad07a,
            Class::Office => 0x63baca,
            Class::Culture => 0xd6b2ff,
            Class::Decor => 0xe1d1af,
        },
    }
}
fn scaled(x: i32, z: f32) -> i32 {
    (x as f32 * z).round() as i32
}
fn size(k: Kind) -> usize {
    if let Project(id) = k {
        catalog::get(id).size.max(1)
    } else {
        1
    }
}
fn id(k: Kind) -> &'static str {
    if let Project(i) = k {
        catalog::get(i).id
    } else {
        ""
    }
}
fn zone(k: Kind) -> bool {
    matches!(k, Home | Office | Shop | Factory)
}
fn hash(n: u32) -> u32 {
    let a = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    let b = (a ^ (a >> 15)).wrapping_mul(0x846ca68b);
    b ^ (b >> 16)
}

fn blend(p: &mut Canvas, x: i32, y: i32, c: u32, a: u32) {
    if (0..p.w).contains(&x) && (0..p.h).contains(&y) {
        let d = &mut p.rgb[(y * p.w + x) as usize];
        *d = mix(*d, c, a);
    }
}
fn diamond(p: &mut Canvas, x: i32, y: i32, r: i32, c: u32, a: u32) {
    for dy in -r / 2..=r / 2 {
        let w = r - 2 * dy.abs();
        if a == 255 {
            p.rect(x - w, y + dy, 2 * w + 1, 1, c);
        } else if (0..p.h).contains(&(y + dy)) {
            for px in (x - w).max(0)..=(x + w).min(p.w - 1) {
                blend(p, px, y + dy, c, a);
            }
        }
    }
}
fn border(p: &mut Canvas, x: i32, y: i32, r: i32, c: u32) {
    for dy in [-r / 2, r / 2] {
        p.line(x - r, y, x, y + dy, c);
        p.line(x, y + dy, x + r, y, c);
    }
}
/// A reusable 1:1 sprite surface keeps the drawing code independent of the
/// fractional camera zoom. KEY is beyond the range of any RGB colour.
struct Stamp {
    pixels: Canvas,
    x: i32,
    y: i32,
}
impl Stamp {
    fn new(s: i32, above: i32) -> Self {
        let x = s * 32 + 8;
        let y = s * 16 + above;
        Self {
            pixels: Canvas::new(2 * x + 1, y + s * 16 + 9),
            x,
            y,
        }
    }
    fn reset(&mut self) {
        self.pixels.rgb.fill(KEY);
    }
    fn paste(&self, p: &mut Canvas, x: i32, y: i32, z: f32) {
        self.composite(p, x, y, z, None);
    }
    fn composite(
        &self,
        p: &mut Canvas,
        x: i32,
        y: i32,
        z: f32,
        mut front: Option<(&mut [i32], i32, i32)>,
    ) {
        let src = &self.pixels;
        let (l, t) = (x - scaled(self.x, z), y - scaled(self.y, z));
        let (r, b) = (
            (l + scaled(src.w, z)).min(p.w),
            (t + scaled(src.h, z)).min(p.h),
        );
        if l >= r || t >= b || r < 0 || b < 0 {
            return;
        }
        let inv = 1. / z;
        for dy in t.max(0)..b {
            let sy = (((dy - t) as f32 * inv) as i32).min(src.h - 1);
            let a = (sy * src.w) as usize;
            let base = (dy * p.w) as usize;
            for dx in l.max(0)..r {
                let sx = (((dx - l) as f32 * inv) as i32).min(src.w - 1);
                let c = src.rgb[a + sx as usize];
                if c != KEY {
                    let at = base + dx as usize;
                    // Front edge of a rotated isometric rectangle, per screen
                    // column. A long pavement cannot occlude a nearer roof.
                    if let Some((depth, tip, foot)) = front.as_mut() {
                        let here = *foot - (dx - *tip).abs() / 2;
                        if here < depth[at] {
                            continue;
                        }
                        depth[at] = here;
                    }
                    p.rgb[at] = c;
                }
            }
        }
    }
}

// Distant views can contain over 16,000 lots. Rasterize repeated styles once
// per frame, then copy only non-transparent pixels. No cache survives a
// turn, new season, animation tick or change to the simulation.
struct Distant(Vec<(i32, i32, u32)>);
impl Distant {
    fn from_stamp(src: &Stamp, z: f32) -> Self {
        let (w, h) = (scaled(src.pixels.w, z), scaled(src.pixels.h, z));
        let mut points = Vec::new();
        let inv = 1. / z;
        for dy in 0..h {
            let sy = (((dy as f32) * inv) as i32).min(src.pixels.h - 1);
            for dx in 0..w {
                let sx = (((dx as f32) * inv) as i32).min(src.pixels.w - 1);
                let c = src.pixels.rgb[(sy * src.pixels.w + sx) as usize];
                if c != KEY {
                    points.push((dx - scaled(src.x, z), dy - scaled(src.y, z), c));
                }
            }
        }
        Self(points)
    }
    fn paste(&self, p: &mut Canvas, x: i32, y: i32) {
        for &(dx, dy, c) in &self.0 {
            p.pixel(x + dx, y + dy, c);
        }
    }
}
pub struct Scene<'a> {
    pub town: &'a Town,
    pub stats: &'a Stats,
    pub view: View,
    pub hover: Option<usize>,
    pub tool: Option<Kind>,
    pub time: u32,
    pub hour: f32,
    pub layer: u8,
    pub alerts: bool,
    pub life: Option<&'a Life>,
}

impl Scene<'_> {
    fn near(&self, t: Tile) -> [Option<usize>; 4] {
        DIRS.map(|(du, dv)| self.view.index(t.u + du, t.v + dv))
    }
    fn seed(&self, i: usize) -> u32 {
        hash(self.town.seed ^ (i as u32).wrapping_mul(0x9e3779b9))
    }
    fn served(&self, i: usize) -> bool {
        self.stats.served.get(i).copied().unwrap_or(false)
    }
    /// T793 L101143 marks a finished building only while it has no power. An
    /// empty zone, and the classic town, also need a street or water.
    fn stalled(&self, i: usize) -> bool {
        if self.town.n == crate::sim::N || self.town.cells[i].level == 0 {
            !self.served(i)
        } else {
            !self.stats.powered.contains(&i)
        }
    }
    fn position(&self, p: &Canvas, i: usize, s: usize) -> (i32, i32) {
        let (u, v) = self.view.coords(i);
        if s == 1 || i % self.view.n + s > self.view.n || i / self.view.n + s > self.view.n {
            return self.view.at(u, v, p.w, p.h);
        }
        let (a, b) = self.view.coords(i + (self.view.n + 1) * (s - 1));
        let (x, y) = self.view.at(u.min(a), v.min(b), p.w, p.h);
        (x, y + scaled(16 * (s as i32 - 1), self.view.zoom))
    }
    fn layered(&self, i: usize, ids: &[&str]) -> bool {
        self.town
            .layers(i)
            .iter()
            .any(|&l| ids.contains(&catalog::get(l).id))
    }

    pub fn draw(&self, p: &mut Canvas) {
        let mut sky = light::Sky::new(self);
        sky.clear(p);
        if self.town.n != self.view.n || self.town.cells.len() != self.view.n * self.view.n {
            return;
        }
        let z = self.view.zoom;
        let tiles = self.view.visible(p.w, p.h, 9);
        let blocks = blocks::parcels(self.town);
        let mut small = std::collections::HashMap::new();
        let mut depth = if z >= 0.65 && !blocks.is_empty() {
            vec![i32::MIN; p.rgb.len()]
        } else {
            Vec::new()
        };
        let mut ground = landscape::Ground::new(self, &sky);
        landscape::perimeter(self, p, &tiles);
        let mut props = Stamp::new(1, 40);
        let mut trees = Stamp::new(1, 56);
        let mut lots = Stamp::new(1, 164);
        let mut objects = Vec::new();
        let mut moving = street::moving(self, p);
        let mut responders = rescue::moving(self, p);
        // Interleave both fleets with lots in the same rotated depth order.
        let mut traffic_until = |depth: i32, p: &mut Canvas, sky: &mut light::Sky| {
            loop {
                let next = moving.last().map(|m| m.depth);
                if responders
                    .last()
                    .is_some_and(|q| q.depth <= depth && next.is_none_or(|d| q.depth < d))
                {
                    responders.pop().unwrap().paint(p, sky, z);
                } else if next.is_some_and(|d| d <= depth) {
                    moving.pop().unwrap().paint(p, sky, z);
                } else {
                    break;
                }
            }
        };
        for &t in &tiles {
            if t.x >= -scaled(42, z)
                && t.x <= p.w + scaled(42, z)
                && t.y >= -scaled(25, z)
                && t.y <= p.h + scaled(48, z)
            {
                ground.draw(self, p, t, &mut sky);
            }
        }
        if ground.has_water && z >= 0.5 {
            landscape::navigate(self, p, &tiles);
        }
        for &t in &tiles {
            let k = self.town.cells[t.i].kind;
            let layers = self.town.layers(t.i);
            if (k.is_road() || street::path(k) || !layers.is_empty())
                && t.x >= -scaled(42, z)
                && t.x <= p.w + scaled(42, z)
                && t.y >= -scaled(20, z)
                && t.y <= p.h + scaled(42, z)
            {
                props.reset();
                street::surface(self, t, &mut props, &mut sky);
                props.paste(p, t.x, t.y, z);
            }
            if k.is_road()
                || street::path(k)
                || matches!(k, Water | Grass | Hill)
                || self.town.anchor(t.i) != t.i
            {
                continue;
            }
            let s = self
                .town
                .towers
                .get(&t.i)
                .copied()
                .unwrap_or_else(|| size(k));
            let block = blocks.get(&t.i).copied();
            if block.is_some_and(|b| b.w == 0) {
                continue;
            }
            if z < 0.5 && k != Tree {
                let level = self.town.cells[t.i].level;
                if !zone(k) || level > 0 {
                    let (a, b) = self.position(p, t.i, s);
                    diamond(p, a, b, scaled(32 * s as i32, z), 0x14100a, 71);
                    let width = if s >= 2 {
                        4
                    } else {
                        1 + i32::from(level.clamp(1, 3))
                    };
                    let c = if sky.night && (k == Power || self.stats.powered.contains(&t.i)) {
                        0xffd693
                    } else {
                        match k {
                            Home => 0x58c470,
                            Shop => 0x5aa0e8,
                            Factory => 0xe8b23e,
                            _ => tint(k),
                        }
                    };
                    p.rect(t.x - width / 2, t.y - width / 2, width, width, c);
                }
                continue;
            }
            let (x, y) = if let Some(b) = block {
                let end = t.i + (b.h - 1) * self.town.n + b.w - 1;
                let (u, v) = self.view.coords(end);
                let (ex, ey) = self.view.at(u, v, p.w, p.h);
                ((t.x + ex) / 2, (t.y + ey) / 2)
            } else if k == Tree {
                (t.x, t.y + scaled(16, z))
            } else if s == 1 {
                (t.x, t.y)
            } else {
                self.position(p, t.i, s)
            };
            let span = block.map_or(2 * s, |b| b.w + b.h);
            let r = scaled(16 * span as i32 + 8, z);
            if x < -r
                || x > p.w + r
                || y < -r / 2
                || y > p.h
                    + r / 2
                    + scaled(
                        if s > 1 && zone(k) {
                            405
                        } else if s > 1 {
                            225
                        } else {
                            164
                        },
                        z,
                    )
            {
                continue;
            }
            objects.push((y + r / 2, x, y, t.i, s, block));
        }
        for &(_, x, y, i, s, block) in &objects {
            let cell = self.town.cells[i];
            if z >= 0.5 && (!zone(cell.kind) || cell.level > 0) {
                if let Some(b) = block {
                    for dy in 0..b.h {
                        for dx in 0..b.w {
                            let (u, v) = self.view.coords(i + dy * self.town.n + dx);
                            let (a, c) = self.view.at(u, v, p.w, p.h);
                            sky.shadow(p, a, c, 1, cell, z);
                        }
                    }
                } else {
                    sky.shadow(p, x, y, s as i32, cell, z);
                }
            }
        }
        // Multi-tile lots are represented by one building, including when
        // rotation moves the north-west anchor behind the other corners.
        objects.sort_by_key(|&(d, x, ..)| (d, -x));
        let mut big = std::collections::BTreeMap::new();
        for (d, x, y, i, s, block) in objects {
            traffic_until(d, p, &mut sky);
            let Cell { kind, level } = self.town.cells[i];
            let dim = block.map_or(s, |b| (b.w + b.h).div_ceil(2));
            let height = if block.is_some() {
                164
            } else if zone(kind) {
                405
            } else {
                225
            };
            let stamp = if kind == Tree {
                &mut trees
            } else if dim == 1 {
                &mut lots
            } else {
                big.entry((dim, height))
                    .or_insert_with(|| Stamp::new(dim as i32, height))
            };
            let building = zone(kind) && level == 0 && self.served(i);
            let seed = if kind == Tree {
                ground.tree_seed(self, i, self.seed(i))
            } else if block.is_some() || (s > 1 && zone(kind)) {
                blocks::style(self.town, i)
            } else {
                self.seed(i)
            };
            let draw = |stamp: &mut Stamp, variant: u32| {
                stamp.reset();
                if let Some(b) = block {
                    crate::art::block(
                        &mut stamp.pixels,
                        stamp.x,
                        stamp.y,
                        kind,
                        level.max(1),
                        b.w,
                        b.h,
                        variant,
                        sky.night,
                        self.view.turn,
                        sky.snow,
                    );
                } else if s > 1 && zone(kind) {
                    crate::art::tower(
                        &mut stamp.pixels,
                        stamp.x,
                        stamp.y,
                        kind,
                        s,
                        variant,
                        self.time,
                        sky.night,
                        self.town.day,
                        self.view.turn,
                        sky.snow,
                    );
                } else {
                    crate::art::draw(
                        &mut stamp.pixels,
                        stamp.x,
                        stamp.y,
                        kind,
                        level,
                        variant,
                        self.time,
                        sky.night,
                        self.town.day,
                        self.view.turn,
                        building,
                        sky.snow,
                    );
                }
            };
            if z < 0.65 {
                let group = match kind {
                    Home => 1,
                    Shop => 2,
                    Factory => 3,
                    Office => 4,
                    Tree => 5,
                    Power => 6,
                    Tower => 7,
                    Project(id) => u32::from(id) + 9,
                    _ => 8,
                };
                let variant = if kind == Tree {
                    seed % 11
                } else if group < 6 {
                    seed % 16
                } else {
                    seed % 3
                };
                let sprite = small
                    .entry((
                        group,
                        level,
                        s,
                        building,
                        variant,
                        block.map(|b| (b.w, b.h)),
                    ))
                    .or_insert_with(|| {
                        draw(
                            stamp,
                            if zone(kind) {
                                seed
                            } else if kind == Tree {
                                variant + 110
                            } else {
                                hash(variant + 17)
                            },
                        );
                        Distant::from_stamp(stamp, z)
                    });
                sprite.paste(p, x, y);
            } else {
                draw(stamp, seed);
                if ground.has_water {
                    ground.reflect(self, p, stamp, x, y, s as i32);
                }
                if kind == Tree {
                    let age = landscape::spatial(i % self.town.n, i / self.town.n, 780) as f32;
                    let wind = (self.time as f32 * 0.13
                        + (i % self.town.n) as f32 * 0.7
                        + (i / self.town.n) as f32 * 1.3)
                        .sin();
                    stamp.paste(p, x + (wind * z).round() as i32, y, z * (0.74 + age * 0.50));
                } else {
                    let point = block.map_or(x, |b| {
                        let offset = (b.w as i32 - b.h as i32) * 16;
                        x + scaled(
                            if self.view.turn & 1 == 0 {
                                offset
                            } else {
                                -offset
                            },
                            z,
                        )
                    });
                    let front = if depth.is_empty() {
                        None
                    } else {
                        Some((depth.as_mut_slice(), point, d))
                    };
                    stamp.composite(p, x, y, z, front);
                }
            }
            if kind == Tree {
                sky.leaves(self, p, x, y, self.seed(i));
            }
            if self.town.incidents.contains_key(&i) {
                sky.smoke(self, p, x, y);
            }
        }
        traffic_until(i32::MAX, p, &mut sky);
        sky.finish(self, p, &depth);
        if self.layer != 0
            || self
                .tool
                .is_some_and(|k| matches!(id(k), "gaswell" | "oilwell" | "mine"))
        {
            self.overlay(p, &tiles);
        }
        if self.alerts {
            for &t in &tiles {
                let c = self.town.cells[t.i];
                if zone(c.kind)
                    && self.stalled(t.i)
                    && self.layer == 0
                    && z >= 0.5
                    && self.town.anchor(t.i) == t.i
                {
                    let y = t.y - scaled(20 + i32::from(c.level) * 14, z);
                    p.ellipse(t.x, y, 6, 6, 0x582932);
                    p.ellipse(t.x, y, 5, 5, 0xd04d38);
                    p.rect(t.x - 1, y - 3, 2, 4, 0xfff6dd);
                    p.rect(t.x - 1, y + 2, 2, 1, 0xfff6dd);
                }
            }
        }
        if let Some(i) = self.hover.filter(|&i| i < self.town.cells.len()) {
            let (i, s, c) = if let Some(k) = self.tool {
                (
                    i,
                    size(k),
                    if self.town.can_place(i, k).is_err() {
                        0xf45157
                    } else {
                        tint(k)
                    },
                )
            } else {
                let root = self.town.anchor(i);
                let side = self
                    .town
                    .towers
                    .get(&root)
                    .copied()
                    .unwrap_or_else(|| size(self.town.cells[i].kind));
                (root, side, 0xfff3a8)
            };
            let (x, y) = self.position(p, i, s);
            let r = scaled(32 * s as i32, z);
            diamond(p, x, y, r, c, 78);
            border(p, x, y, r, 0x253646);
            border(p, x, y, r - 1, c);
            border(p, x, y, r - 2, c);
        }
    }

    fn overlay(&self, p: &mut Canvas, tiles: &[Tile]) {
        let r = scaled(32, self.view.zoom) + 1;
        let extracting = self.tool.map_or("", id);
        for &t in tiles {
            if t.x < -r || t.x > p.w + r || t.y < -r || t.y > p.h + r {
                continue;
            }
            let k = self.town.cells[t.i].kind;
            let served = self.served(t.i);
            let root = self.town.anchor(t.i);
            let flags = self.stats.coverage.get(&root).copied().unwrap_or(0);
            let coverage = (flags & 31).count_ones();
            let class = if let Project(a) = k {
                Some(catalog::get(a).class)
            } else {
                None
            };
            let residential = k == Home || class == Some(Class::Housing);
            let lot = zone(k) || residential;
            let fumes = u32::from(self.stats.fumes.get(&root).copied().unwrap_or(0));
            let powered = if k.is_road() {
                served
            } else {
                self.stats.powered.contains(&root) || served
            };
            let resource = self.town.resources.get(t.i).copied().unwrap_or(0);
            let color = if matches!(
                (extracting, resource),
                ("oilwell" | "gaswell", 1) | ("mine", 2)
            ) {
                0xffdd74
            } else {
                match self.layer {
                    1 if self.layered(t.i, &["hvline", "lvline", "udline", "ugcable"])
                        || k == Power =>
                    {
                        0xffcf55
                    }
                    1 if k.is_road() || zone(k) => {
                        if powered {
                            0x7adb90
                        } else {
                            0xde464a
                        }
                    }
                    2 if self.layered(t.i, &["waterMain", "wpipe", "sewerMain"]) || k == Tower => {
                        0x58d5fe
                    }
                    2 if self.stats.sewer.contains(&root) => 0x61ecbd,
                    2 if zone(k) => {
                        if served {
                            0x63c9e7
                        } else {
                            0xe88451
                        }
                    }
                    3 => mix(0x69cd8d, 0xdf3941, (fumes * 10).min(255)),
                    4 if k.is_road() => {
                        let near = self
                            .near(t)
                            .iter()
                            .flatten()
                            .filter(|&&i| self.town.cells[i].kind.is_road())
                            .count() as i32;
                        mix(
                            0x69cd8d,
                            0xe34332,
                            (self.stats.traffic + 8 * (near - 2)).clamp(0, 100) as u32 * 255 / 100,
                        )
                    }
                    5 => mix(
                        0xa65342,
                        0x72f8c2,
                        (81 + coverage * 29 + u32::from(served) * 25).saturating_sub(fumes * 4),
                    ),
                    6 if coverage > 0 => mix(0xf3cd69, 0x51d78c, coverage.min(5) * 51),
                    6 if zone(k) => 0xde464a,
                    7 if self.layered(t.i, &["rail", "tram"]) => 0xfbdd70,
                    7 if class == Some(Class::Transit) => 0x5fccec,
                    8 if resource == 1 => 0xffcd48,
                    8 if resource == 2 => 0xc796ff,
                    // Crime pressure, waste collection and resilience are local
                    // indicators, not a second set of hidden simulation counters.
                    9 if lot => {
                        let unprotected = if flags & 1 != 0 { 0 } else { 65 };
                        let risk = ((100 - self.stats.happy + unprotected) as f32
                            * self.town.policy.crime)
                            .clamp(0., 130.);
                        mix(0x53df9b, 0xf44544, (risk * 1.96) as u32)
                    }
                    10 if class == Some(Class::Waste) => 0x8beff7,
                    10 if lot || k.is_road() => {
                        let backlog = self.town.waste.clamp(0, 180) as u32;
                        mix(0x59cc92, 0xf6593f, backlog + if powered { 0 } else { 70 })
                    }
                    11 if self.layered(t.i, &["sewerMain", "wpipe"]) || id(k) == "sewage" => {
                        0x47d0ff
                    }
                    11 if lot => {
                        if self.stats.sewer.contains(&root) {
                            0x57e3ac
                        } else {
                            0xf78d55
                        }
                    }
                    12 if residential => {
                        if self.town.towers.contains_key(&root) {
                            0x50c1ef
                        } else if k == Home {
                            [0xf1c975, 0xacf497, 0x62d38e, 0x1eaa76]
                                [self.town.cells[t.i].level.min(3) as usize]
                        } else {
                            0x68e6c7
                        }
                    }
                    13 if lot => mix(0xdb5949, 0x67df99, (flags & 11).count_ones() * 85),
                    14 if self.town.incidents.contains_key(&root) => {
                        let days = u32::from(self.town.incidents[&root]);
                        mix(0xffc237, 0xf63939, (days * 25).min(255))
                    }
                    14 if lot => 0x5ea588,
                    15 if class == Some(Class::Education) => 0xb9a4fb,
                    16 if class == Some(Class::Health) => 0xff9ad9,
                    17 if class == Some(Class::Safety)
                        && matches!(
                            id(k),
                            "fire"
                                | "centralBrigadeHQ014"
                                | "fireApplianceGarage014"
                                | "edwardianFireStation"
                        ) =>
                    {
                        0xffda61
                    }
                    15..=17 if lot => {
                        let mask = [4, 8, 2][usize::from(self.layer - 15)];
                        if flags & mask != 0 {
                            0x64d6a0
                        } else {
                            0xe9574e
                        }
                    }
                    _ => continue,
                }
            };
            diamond(p, t.x, t.y, r, color, 124);
        }
        if self.layer == 7
            && let Some(life) = self.life
        {
            let (width, height) = (p.w, p.h);
            let pt = |&i: &usize| {
                let (u, v) = self.view.coords(i);
                self.view.at(u, v, width, height)
            };
            for (j, (mode, route, stations)) in life.map_routes().enumerate() {
                let color = [0xee8265, 0x5bdefa, 0xd9acff, 0xffc341][j % 4];
                for (segment, seg) in route.windows(2).enumerate() {
                    if mode == 3 && segment % 2 == 1 {
                        continue;
                    }
                    let (x, y) = pt(&seg[0]);
                    let (u, v) = pt(&seg[1]);
                    if x.max(u) < 0 || y.max(v) < 0 || x.min(u) >= p.w || y.min(v) >= p.h {
                        continue;
                    }
                    p.line(x, y - 1, u, v - 1, 0x202938);
                    p.line(x, y, u, v, color);
                    p.line(x, y + 1, u, v + 1, color);
                }
                for stop in stations.iter().chain(route.first()).chain(route.last()) {
                    let (x, y) = pt(stop);
                    p.ellipse(x, y, 5, 5, 0xffffff);
                    p.ellipse(x, y, 3, 3, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_turns_and_zoom_levels_hit_the_same_tile() {
        for n in [20, 72, 108, 144, 216, 432, 648, 1000] {
            for turn in 0..4 {
                for zoom in STOPS.into_iter().chain([0.45, 0.75, 1.5]) {
                    let mut view = View {
                        n,
                        turn,
                        zoom,
                        pan: (0, 0),
                    };
                    for i in [0, n - 1, n * n / 2, n * n / 2 + n / 2, n * n - 1] {
                        view.center_on(i);
                        let (x, y) = view.point(i);
                        assert_eq!(view.pick(x, y), Some(i));
                        assert_eq!(view.pick(W / 2, H / 2), Some(i));
                        assert_eq!(x, W / 2);
                        assert!((y - H / 2 - scaled(16, zoom)).abs() <= 1);
                        let j = i / 3;
                        let (x, y) = view.point(j);
                        assert_eq!(view.pick(x, y), Some(j));
                    }
                }
            }
        }
    }
    #[test]
    fn zoom_preserves_pointer_and_viewport_work_is_bounded() {
        let mut view = View {
            n: 1000,
            turn: 1,
            zoom: 0.25,
            pan: (0, 0),
        };
        let (x, y) = view.point(507490);
        for _ in 0..10 {
            view.zoom_by(1, x, y);
            assert_eq!(view.pick(x, y), Some(507490));
        }
        assert_eq!(view.zoom, 8.);
        view.zoom_by(-10, x, y);
        assert_eq!(view.zoom, 0.25);
        assert!(view.visible(W, H, 9).len() < 22000);
        view.center_on(0);
        assert_eq!(view.pick(W / 2, H / 2 - 8), None);
    }
    #[test]
    fn only_a_building_without_power_gets_a_mark() {
        let mut town = Town::generate(72, 777, 0);
        town.cells.fill(Cell {
            kind: Grass,
            level: 0,
        });
        let home = 36 * 72 + 36;
        town.cells[home + 72].kind = Road;
        town.cells[home] = Cell {
            kind: Home,
            level: 1,
        };
        let mut stats = town.stats();
        let mut view = View {
            n: 72,
            turn: 0,
            zoom: 1.,
            pan: (0, 0),
        };
        view.center_on(home);
        let marked = |town: &Town, stats: &Stats| {
            let [plain, alert] = [false, true].map(|alerts| {
                let mut p = Canvas::new(390, 244);
                let scene = Scene {
                    town,
                    stats,
                    view,
                    hover: None,
                    tool: None,
                    time: 5,
                    hour: 12.,
                    layer: 0,
                    alerts,
                    life: None,
                };
                scene.draw(&mut p);
                p.rgb
            });
            plain != alert
        };
        assert!(marked(&town, &stats));
        // It has power now and still no water.
        stats.powered.insert(home);
        assert!(!stats.served[home]);
        assert!(!marked(&town, &stats));
        // An empty lot by the street waits for nobody. Far from it nothing
        // can grow.
        town.cells[home].level = 0;
        stats.powered.clear();
        stats.served[home] = true;
        assert!(!marked(&town, &stats));
        stats.served[home] = false;
        assert!(marked(&town, &stats));
    }
    #[test]
    fn draw_is_deterministic_and_uses_the_destination_viewport() {
        let town = Town::generate(72, 777, 0);
        let stats = town.stats();
        let mut view = View {
            n: 72,
            turn: 0,
            zoom: 1.,
            pan: (0, 0),
        };
        view.center_on(crate::terrain::spawn(&town.cells, 72, 777));
        let render = |hour, layer| {
            let mut p = Canvas::new(390, 244);
            let scene = Scene {
                town: &town,
                stats: &stats,
                view,
                hover: None,
                tool: None,
                time: 5,
                hour,
                layer,
                alerts: false,
                life: None,
            };
            scene.draw(&mut p);
            assert!(p.rgb.iter().all(|&c| c < KEY));
            p.rgb
        };
        let day = render(12., 0);
        assert_eq!(day, render(12., 0));
        assert_ne!(day, render(0., 0));
        assert_ne!(day, render(12., 3));
        for layer in 1..=17 {
            assert_eq!(render(12., layer).len(), day.len());
        }
    }
}
