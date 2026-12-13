//! Map space uses whole pixels. Camera rotation permutes grid coordinates,
//! so the same inverse projection serves every tool, zoom and orientation.
use crate::{
    art::building,
    canvas::{Canvas, H, W, mix},
    sim::{
        Kind::{self, *},
        N, Stats, Town,
    },
};

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub zoom: i32,
    pub turn: u8,
    pub pan: (i32, i32),
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 2,
            turn: 0,
            pan: (0, 0),
        }
    }
}

fn rotate(mut u: i32, mut v: i32, turn: u8) -> (i32, i32) {
    for _ in 0..turn % 4 {
        (u, v) = (v, N as i32 - 1 - u);
    }
    (u, v)
}

impl View {
    fn origin(&self) -> (i32, i32) {
        (W / 2 / self.zoom + self.pan.0, 390 / self.zoom + self.pan.1)
    }
    fn project(&self, u: i32, v: i32) -> (i32, i32) {
        let (x, y) = self.origin();
        (x + 24 * (u - v), y + 12 * (u + v - N as i32 + 1))
    }
    pub fn point(&self, i: usize) -> (i32, i32) {
        let (u, v) = rotate((i % N) as i32, (i / N) as i32, self.turn);
        let (x, y) = self.project(u, v);
        (x * self.zoom, y * self.zoom)
    }
    fn index(&self, u: i32, v: i32) -> Option<usize> {
        let (a, b) = rotate(u, v, 4 - self.turn);
        ((0..N as i32).contains(&a) && (0..N as i32).contains(&b))
            .then(|| (b as usize) * N + a as usize)
    }
    pub fn pick(&self, x: i32, y: i32) -> Option<usize> {
        let (cx, cy) = self.origin();
        let dx = (x / self.zoom - cx) as f32 / 24.;
        let dy = (y / self.zoom - cy) as f32 / 12. + (N - 1) as f32;
        self.index(
            ((dy + dx) * 0.5).round() as i32,
            ((dy - dx) * 0.5).round() as i32,
        )
    }
    pub fn shift(&mut self, dx: i32, dy: i32) {
        self.pan.0 = (self.pan.0 + dx).clamp(-480, 480);
        self.pan.1 = (self.pan.1 + dy).clamp(-240, 240);
    }
    pub fn zoom_by(&mut self, d: i32, x: i32, y: i32) {
        let before = self.origin();
        let (local_x, local_y) = (x / self.zoom - before.0, y / self.zoom - before.1);
        self.zoom = (self.zoom + d).clamp(1, 4);
        let after = self.origin();
        self.shift(
            x / self.zoom - after.0 - local_x,
            y / self.zoom - after.1 - local_y,
        );
    }
}

pub fn tint(k: Kind) -> u32 {
    match k {
        Home => 0x68d197,
        Shop => 0x61b9ee,
        Factory => 0xf4b75f,
        Power => 0xffd270,
        Tower => 0x6acfe3,
        Park | Tree => 0x92cb77,
        Clear => 0xff8e73,
        Road => 0xabbecd,
        _ => 0xe7f5db,
    }
}

fn diamond(p: &mut Canvas, x: i32, y: i32, w: i32, c: u32) {
    p.poly(&[(x - w, y), (x, y - w / 2), (x + w, y), (x, y + w / 2)], c);
}

fn border(p: &mut Canvas, x: i32, y: i32, w: i32, c: u32) {
    for d in [-1, 1] {
        p.line(x - w, y, x, y + d * w / 2, c);
        p.line(x, y + d * w / 2, x + w, y, c);
    }
}

fn street(p: &mut Canvas, x: i32, y: i32, roads: [bool; 4], t: u32, seed: u32, night: bool) {
    let dirs: [(i32, i32); 4] = [(12, 6), (-12, 6), (-12, -6), (12, -6)];
    for (r, color) in [(14, 0x768781), (12, 0xeed8aa), (9, 0x53657a)] {
        diamond(p, x, y, r, color);
        for (&on, (dx, dy)) in roads.iter().zip(dirs) {
            if !on {
                continue;
            }
            let sign = (dx * dy).signum();
            let (a, b) = (r, -r / 2 * sign);
            p.poly(
                &[
                    (x - a, y - b),
                    (x + a, y + b),
                    (x + dx + a, y + dy + b),
                    (x + dx - a, y + dy - b),
                ],
                color,
            );
        }
    }
    for (&on, (dx, dy)) in roads.iter().zip(dirs) {
        if on {
            p.line(
                x + dx / 2,
                y + dy / 2,
                x + dx * 5 / 6,
                y + dy * 5 / 6,
                0xfae4a4,
            );
        }
    }
    if seed.is_multiple_of(4) {
        p.line(x, y + 6, x, y - 3, 0x415567);
        p.rect(x - 1, y - 5, 3, 3, if night { 0xffdc83 } else { 0xfff4ce });
    }
    // Tiny passing traffic follows connected streets.
    let phase = (t + seed % 83) % 81;
    if phase < 20 {
        for (a, b) in [(0, 2), (1, 3)] {
            if roads[a] && roads[b] {
                let (dx, dy) = dirs[a];
                let (u, v) = (
                    x + dx * (phase as i32 - 10) / 10,
                    y + dy * (phase as i32 - 10) / 10,
                );
                p.rect(u - 3, v - 1, 7, 3, 0x2a4354);
                p.rect(
                    u - 3,
                    v - 3,
                    6,
                    3,
                    if seed.is_multiple_of(2) {
                        0xf3aa59
                    } else {
                        0xfff1d8
                    },
                );
                p.rect(u - 2, v - 4, 3, 2, 0x78b8c8);
                if night {
                    p.pixel(u + 3, v, 0xffdc83);
                }
                break;
            }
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
}
impl Scene<'_> {
    pub fn draw(&self, p: &mut Canvas) {
        let t = self.time;
        let night = !(6.0..18.5).contains(&self.hour);
        let dim = ((self.hour - 12.25).abs() - 4.25).clamp(0., 3.) / 3.;
        let view = self.view;
        let (w, h) = (
            (W + view.zoom - 1) / view.zoom,
            (H + view.zoom - 1) / view.zoom,
        );
        if (w, h) != (p.w, p.h) {
            *p = Canvas::new(w, h);
        }
        for y in 0..h {
            p.rect(0, y, w, 1, mix(0x76c6ce, 0x388ca8, (y * 220 / h) as u32));
        }
        for i in 0..220 {
            let x = (i * 377 + 13 * (i % 13) + (t / 5) as i32) % w;
            let y = (i * 137 + i * i * 11) % h;
            p.rect(
                x,
                y,
                2 + i % 9,
                1,
                if i % 2 == 0 { 0x91d6ce } else { 0x5bb2be },
            );
        }
        for layer in 0..=(N as i32 - 1) * 2 {
            for u in 0..N as i32 {
                let v = layer - u;
                let Some(i) = view.index(u, v) else { continue };
                let (x, y) = view.project(u, v);
                if x < -28 || y < -20 || x > w + 28 || y > h + 65 {
                    continue;
                }
                let cell = self.town.cells[i];
                let kind = cell.kind;
                let seed = (i as u32 + 1).wrapping_mul(2654435761).rotate_left(7);
                let neighbors = [(1, 0), (0, 1), (-1, 0), (0, -1)]
                    .map(|(a, b)| view.index(u + a, v + b).map(|j| self.town.cells[j].kind));
                if u == N as i32 - 1 || v == N as i32 - 1 {
                    diamond(p, x, y + 9, 24, 0x316c79);
                    diamond(p, x, y + 7, 24, 0x966d50);
                    diamond(p, x, y + 4, 24, 0xc49767);
                    diamond(p, x, y + 2, 24, 0x638e54);
                }
                let color = match kind {
                    Water => [0x479eb2, 0x469eb6, 0x4aa6b6][seed as usize % 3],
                    Road => 0x9db47a,
                    Factory | Power => 0xc3af83,
                    Shop | Home => 0xb6c687,
                    _ => [0x94c672, 0x9acb74, 0x99c873, 0xa3cd78, 0x95c771][seed as usize % 5],
                };
                diamond(p, x, y, 24, color);
                if kind == Water {
                    for (j, (dx, dy)) in [(12, 6), (-12, 6), (-12, -6), (12, -6)]
                        .into_iter()
                        .enumerate()
                    {
                        if neighbors[j].is_some_and(|k| k != Water) {
                            p.line(x + 2 * dx, y, x, y + 2 * dy, 0xf6da96);
                            p.line(
                                x + 2 * dx - dx.signum() * 2,
                                y,
                                x,
                                y + 2 * dy - dy.signum(),
                                0x93d4b4,
                            );
                        }
                    }
                    for a in 0..3 {
                        let dx = ((seed % 15 + t / 3 + a * 13) % 15) as i32 - 9;
                        p.rect(x + dx, y + a as i32 * 4 - 4, 4, 1, 0x8ce1de);
                    }
                } else {
                    p.line(x - 23, y, x, y + 11, mix(color, 0x537752, 40));
                    p.line(x, y + 11, x + 23, y, mix(color, 0x537752, 35));
                    if matches!(kind, Grass | Tree) {
                        for k in 0..5 {
                            let r = seed.rotate_left(k * 6);
                            let a = (r % 25) as i32 - 12;
                            let b = ((r / 32) % 11) as i32 - 5;
                            p.rect(
                                x + a,
                                y + b,
                                2,
                                1,
                                if k % 2 == 0 { 0x7bb262 } else { 0xbfdd80 },
                            );
                            if r.is_multiple_of(11) {
                                p.pixel(x + a + 1, y + b - 1, 0xfff2be);
                            }
                        }
                    }
                    if kind == Road {
                        street(p, x, y, neighbors.map(|k| k == Some(Road)), t, seed, night);
                    }
                    if matches!(kind, Home | Shop | Factory) && cell.level == 0 {
                        diamond(p, x, y, 19, tint(kind));
                        border(p, x, y, 19, 0xf1f6cf);
                        p.rect(x - 1, y - 8, 2, 9, 0x5d655c);
                        p.rect(x + 1, y - 8, 5, 3, 0xfff0be);
                    }
                    if matches!(kind, Power | Tower | Park | Tree) || cell.level > 0 {
                        p.ellipse(x + 4, y + 1, if kind == Tree { 8 } else { 15 }, 4, 0x698f64);
                        building(p, x, y, kind, cell.level, seed, t, night);
                    }
                    if matches!(kind, Home | Shop | Factory | Power | Tower | Park)
                        && !self.stats.served[i]
                    {
                        let top = y - 13 - 8 * i32::from(cell.level);
                        p.ellipse(x, top, 5, 5, 0xa73f3e);
                        p.rect(x, top - 3, 1, 4, 0xfff4cf);
                        p.pixel(x, top + 2, 0xfff4cf);
                    }
                }
            }
        }
        if dim > 0.0 {
            let a = (dim * 255.) as u32;
            for c in &mut p.rgb {
                if *c == 0xffdc83 {
                    continue;
                }
                let r = (*c >> 16) * 26 / 100;
                let g = ((*c >> 8) & 255) * 39 / 100;
                let b = (*c & 255) * 63 / 100 + 29;
                *c = mix(*c, (r << 16) | (g << 8) | b, a);
            }
        }
        if let Some(i) = self.hover {
            let (x, y) = view.point(i);
            let (x, y) = (x / view.zoom, y / view.zoom);
            let ok = match self.tool {
                None => true,
                Some(k) => {
                    let mut copy = self.town.clone();
                    copy.place(i, k).is_ok()
                }
            };
            border(p, x, y, 24, 0x24495f);
            border(p, x, y, 23, if ok { 0xffffb7 } else { 0xff6956 });
            border(p, x, y, 22, if ok { 0xffef83 } else { 0xff8c6d });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tile_roundtrips_after_turn_and_zoom() {
        for turn in 0..4 {
            for zoom in 1..=4 {
                let view = View {
                    turn,
                    zoom,
                    pan: (-17, 29),
                };
                for i in 0..N * N {
                    let (x, y) = view.point(i);
                    assert_eq!(view.pick(x, y), Some(i));
                }
            }
        }
    }
}
