//! Integer rasterizer used for both isometric tiles and the fixed-resolution HUD.
use std::collections::HashMap;
use std::path::PathBuf;
use swash::{
    CacheKey, FontRef,
    scale::{Render, ScaleContext, Source, image::Image},
};

pub const W: i32 = 1280;
pub const H: i32 = 800;

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub rgb: Vec<u32>,
}

pub fn mix(a: u32, b: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| {
        (((a >> shift) & 255) * (255 - alpha) + ((b >> shift) & 255) * alpha + 127) / 255
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            rgb: vec![0; (w * h) as usize],
        }
    }
    #[inline]
    pub fn pixel(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            self.rgb[(x + y * self.w) as usize] = c;
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (l, r) = (x.max(0), (x + w).min(self.w));
        if l >= r {
            return;
        }
        for row in y.max(0)..(y + h).min(self.h) {
            let s = row * self.w;
            self.rgb[(s + l) as usize..(s + r) as usize].fill(c);
        }
    }
    pub fn line(&mut self, mut x: i32, mut y: i32, tx: i32, ty: i32, c: u32) {
        let (dx, dy) = ((tx - x).abs(), -(ty - y).abs());
        let (sx, sy) = ((tx - x).signum(), (ty - y).signum());
        let mut e = dx + dy;
        loop {
            self.pixel(x, y, c);
            if x == tx && y == ty {
                break;
            }
            let k = 2 * e;
            if k >= dy {
                e += dy;
                x += sx;
            }
            if k <= dx {
                e += dx;
                y += sy;
            }
        }
    }
    pub fn poly(&mut self, pts: &[(i32, i32)], c: u32) {
        let Some(top) = pts.iter().map(|v| v.1).min() else {
            return;
        };
        let bot = pts.iter().map(|v| v.1).max().unwrap();
        let mut hits = Vec::with_capacity(pts.len());
        for y in top.max(0)..=bot.min(self.h - 1) {
            hits.clear();
            for (i, &(x0, y0)) in pts.iter().enumerate() {
                let (x1, y1) = pts[(i + 1) % pts.len()];
                if (y0 > y) != (y1 > y) {
                    hits.push(x0 + (y - y0) * (x1 - x0) / (y1 - y0));
                }
            }
            hits.sort_unstable();
            for pair in hits.as_chunks::<2>().0 {
                self.rect(pair[0], y, pair[1] - pair[0] + 1, 1, c);
            }
        }
        for (i, &(x, y)) in pts.iter().enumerate() {
            let (a, b) = pts[(i + 1) % pts.len()];
            self.line(x, y, a, b, c);
        }
    }
    pub fn ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: u32) {
        if ry == 0 {
            self.rect(x - rx, y, rx * 2 + 1, 1, c);
            return;
        }
        for v in -ry..=ry {
            let r = (rx as f32 * (1.0 - (v * v) as f32 / (ry * ry) as f32).sqrt()).round() as i32;
            self.rect(x - r, y + v, 2 * r + 1, 1, c);
        }
    }
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for (i, d) in [8, 5, 3, 2, 2, 1, 1, 1].into_iter().enumerate() {
            self.rect(x + d, y + i as i32, w - 2 * d, 1, c);
            self.rect(x + d, y + h - i as i32 - 1, w - 2 * d, 1, c);
        }
        self.rect(x, y + 8, w, h - 16, c);
    }
    pub fn scale_from(&mut self, world: &Self, zoom: i32) {
        for (y, row) in self.rgb.chunks_exact_mut(self.w as usize).enumerate() {
            let base = (y / zoom as usize) * world.w as usize;
            for (dst, &src) in row.chunks_mut(zoom as usize).zip(&world.rgb[base..]) {
                dst.fill(src);
            }
        }
    }
    pub fn rgba(&self, dst: &mut [u8]) {
        for (&c, v) in self.rgb.iter().zip(dst.as_chunks_mut::<4>().0) {
            v.copy_from_slice(&(c << 8 | 255).to_be_bytes());
        }
    }
}

type Glyph = (i32, Image);
pub struct Type {
    data: Vec<u8>,
    offset: u32,
    key: CacheKey,
    ctx: ScaleContext,
    cache: HashMap<(char, u16), Glyph>,
}

impl Type {
    pub fn load() -> Self {
        let paths = std::env::var_os("GLIMMER_FONT")
            .map(PathBuf::from)
            .into_iter()
            .chain([
                r"C:\Windows\Fonts\msjhbd.ttc".into(),
                r"C:\Windows\Fonts\msyhbd.ttc".into(),
                r"C:\Windows\Fonts\msjh.ttc".into(),
                "/System/Library/Fonts/PingFang.ttc".into(),
                "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc".into(),
                "/usr/share/fonts/truetype/arphic/uming.ttc".into(),
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".into(),
            ]);
        for path in paths {
            if let Ok(data) = std::fs::read(path)
                && let Some(face) = FontRef::from_index(&data, 0)
                && face.charmap().map('鎮') != 0
            {
                return Self {
                    offset: face.offset,
                    key: face.key,
                    data,
                    ctx: ScaleContext::new(),
                    cache: HashMap::new(),
                };
            }
        }
        panic!("Set GLIMMER_FONT to a TrueType font with Traditional Chinese glyphs");
    }
    pub fn draw(&mut self, p: &mut Canvas, mut x: i32, y: i32, size: u16, color: u32, s: &str) {
        for ch in s.chars() {
            let (advance, glyph) = self.cache.entry((ch, size)).or_insert_with(|| {
                let font = FontRef {
                    data: &self.data,
                    offset: self.offset,
                    key: self.key,
                };
                let id = font.charmap().map(ch);
                let advance = font
                    .glyph_metrics(&[])
                    .scale(size as f32)
                    .advance_width(id)
                    .round() as i32;
                let mut scaler = self.ctx.builder(font).size(size as f32).hint(true).build();
                let mask = Render::new(&[Source::Outline])
                    .render(&mut scaler, id)
                    .unwrap_or_default();
                (advance, mask)
            });
            let m = glyph.placement;
            let y0 = y + size as i32 - m.top - 1;
            for (n, &a) in glyph.data.iter().enumerate() {
                if a == 0 {
                    continue;
                }
                let tx = x + m.left + (n % m.width as usize) as i32;
                let ty = y0 + (n / m.width as usize) as i32;
                if tx >= 0 && ty >= 0 && tx < p.w && ty < p.h {
                    let dst = &mut p.rgb[(ty * p.w + tx) as usize];
                    *dst = mix(*dst, color, a as u32);
                }
            }
            x += *advance;
        }
    }
}
