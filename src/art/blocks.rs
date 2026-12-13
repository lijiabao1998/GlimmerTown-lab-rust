//! Street blocks. Geometry is built in map space, then faces are rasterised
//! a column at a time to keep the window sills parallel with the pavement.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Skin {
    Sandstone,
    Brownstone,
    RedBrick,
    Plaster,
    Ribbon,
    Arcade,
    Hotel,
    Mill,
    Warehouse,
}
use Skin::*;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cap {
    Deck,
    Pitched,
    Hipped,
    Northlight,
}
use Cap::*;

#[derive(Clone, Copy)]
struct Wing {
    a: i32,
    b: i32,
    u: i32,
    v: i32,
    z: i32,
    h: i32,
    skin: Skin,
    cap: Cap,
    bays: i32,
}

impl Wing {
    fn new(u: i32, v: i32, h: i32, skin: Skin, cap: Cap) -> Self {
        Self {
            a: 0,
            b: 0,
            z: 0,
            u: u.max(3),
            v: v.max(3),
            h,
            skin,
            cap,
            bays: 1,
        }
    }
    // Offsets along the parcel's original street edge. Doors, paving and
    // gate openings all use this axis, including after a quarter turn.
    fn entries(self) -> impl Iterator<Item = i32> {
        let span = 2 * self.u;
        let pitch = match self.skin {
            Brownstone => 14,
            RedBrick if self.cap == Hipped => 23,
            _ => 20,
        };
        let count = if span < 9 {
            0
        } else {
            ((span + pitch / 3) / pitch).max(1)
        };
        (0..count).map(move |i| (2 * i + 1) * span / (2 * count))
    }

    fn shift(mut self, a: i32, b: i32, z: i32) -> Self {
        self.a = a;
        self.b = b;
        self.z = z;
        self
    }
}

/// Width and depth are unrotated lot counts. The caller supplies the
/// centre of the whole rectangle and the selected architectural variant.
#[allow(clippy::too_many_arguments)]
pub fn block(
    p: &mut Canvas,
    x: i32,
    y: i32,
    kind: Kind,
    level: u8,
    width: usize,
    depth: usize,
    seed: u32,
    night: bool,
    rotation: u8,
    snow: bool,
) {
    let mut s = Plot {
        p,
        x,
        y,
        seed,
        t: 0,
        turn: rotation & 3,
        night,
        snow,
        season: 1,
    };
    let (w, d) = (width.clamp(1, 4) as i32, depth.clamp(1, 4) as i32);
    let (a, b) = (w * 16, d * 16);
    let span = w.min(d);
    let mut wings = Vec::with_capacity(4);
    let style = seed % 5;
    let tower = seed % 6;
    let mut yard = false;
    let mut plaza = false;
    let l = level.min(3);
    match (kind, l) {
        (Kind::Home, 1) => {
            let wall = 14 + span * 3;
            match style {
                0 if seed == 5 => wings
                    .push(Wing::new(3 * a / 4, 3 * b / 5, wall + 6, Plaster, Deck).shift(0, 2, 0)),
                0 => {
                    yard = true;
                    wings.push(
                        Wing::new(a * 3 / 5, b * 3 / 5, wall, Sandstone, Pitched).shift(
                            -a / 4,
                            -b / 4,
                            0,
                        ),
                    );
                }
                1 => {
                    // Semi-detached cottages have low hipped roofs and a narrow
                    // front garden. A deep parcel holds two separate pairs.
                    // Subdivide a deep run into party walls with their own
                    // short ridges. Leave a recessed joint between neighbours.
                    let pairs = (3 * b / 4 + 8) / 16;
                    let depth = 3 * b / 4 / pairs;
                    for j in 0..pairs {
                        wings.push(
                            Wing::new(
                                4 * a / 5,
                                depth - i32::from(pairs > 1),
                                wall - 2,
                                RedBrick,
                                Hipped,
                            )
                            .shift(
                                -a / 6,
                                (2 * j + 1 - pairs) * depth,
                                0,
                            ),
                        );
                    }
                }
                2 => wings.push(Wing::new(a - 2, 2 * b / 3, wall + 2, RedBrick, Deck).shift(
                    0,
                    -b / 6,
                    0,
                )),
                3 => wings.push(Wing::new(3 * a / 4, 3 * b / 4, wall - 2, Ribbon, Deck)),
                _ => wings.push(Wing::new(
                    5 * a / 6,
                    5 * b / 6,
                    wall + 6,
                    Sandstone,
                    Pitched,
                )),
            }
        }
        (Kind::Home, 2) => {
            let h = 21 + 4 * span;
            match style {
                0 if d >= 3 && w == 1 => {
                    // Detached rear walk-up with a shared green between the two entrances.
                    for j in [-1, 1] {
                        wings.push(Wing::new(a - 1, b / 4, h + 7, Brownstone, Deck).shift(
                            0,
                            j * b * 3 / 5,
                            0,
                        ));
                    }
                }
                0 => wings.push(Wing::new(a - 1, b * 4 / 5, h + 7, Brownstone, Deck).shift(
                    0,
                    -b / 6,
                    0,
                )),
                1 => {
                    wings.push(
                        Wing::new(
                            a - 1,
                            b / 2,
                            h + 6,
                            if d > 1 { Ribbon } else { RedBrick },
                            Deck,
                        )
                        .shift(0, -b / 2, 0),
                    );
                    wings.push(
                        Wing::new(
                            a * 4 / 9,
                            b / 2 - 1,
                            h,
                            if d > 1 { Ribbon } else { Plaster },
                            Deck,
                        )
                        .shift(-a / 2, b / 2, 0),
                    );
                }
                2 => wings.push(Wing::new(
                    4 * a / 5,
                    b - 2,
                    if w.max(d) >= 3 { h + 5 } else { h + h / 3 + 1 },
                    if seed.is_multiple_of(2) && span > 1 {
                        RedBrick
                    } else {
                        Plaster
                    },
                    Deck,
                )),
                3 => wings.push(Wing::new(3 * a / 4, 2 * b / 3, h + 2, Ribbon, Deck)),
                _ => wings.push(Wing::new(
                    4 * a / 5,
                    4 * b / 5,
                    h + h / 4 + 2,
                    Sandstone,
                    Pitched,
                )),
            }
        }
        (Kind::Home | Kind::Shop, 3) => {
            let shop = kind == Kind::Shop;
            let h = 26 + 5 * span;
            match tower {
                0 if !shop => wings.push(Wing::new(a - 1, 2 * b / 3, h + 6, Brownstone, Deck)),
                0 | 1 | 3 | 4 if tower != 1 || !shop => {
                    let core = if shop && tower == 4 || !shop && tower == 3 {
                        3
                    } else {
                        2
                    };
                    let podium = h / 3;
                    let mat = if shop {
                        if tower == 3 { Hotel } else { Arcade }
                    } else {
                        Plaster
                    };
                    let shaft = if core == 3 { Ribbon } else { mat };
                    plaza = w * d >= 4;
                    if plaza {
                        // The rear gallery faces an open green, leaving a
                        // clear view of the base of the taller shaft.
                        wings.push(Wing::new(5 * a / 6, b / 4, podium, mat, Deck).shift(
                            0,
                            -2 * b / 3,
                            0,
                        ));
                    } else {
                        wings.push(Wing::new(a - 1, b - 1, podium, mat, Deck));
                    }
                    let bottom = if plaza { 0 } else { podium };
                    if shaft == Ribbon && span >= 2 {
                        // Large glazed towers step back twice. Keep each
                        // shoulder wide enough for the pale parapet.
                        let (u, v) = (a * 3 / 10, b * 3 / 10);
                        let body = 2 * h + 17;
                        let penthouse = h / 2 + 2;
                        wings.push(Wing::new(u, v, body, Ribbon, Deck).shift(0, 0, bottom));
                        wings.push(
                            Wing::new(2 * u / 3, 2 * v / 3, penthouse, Ribbon, Deck).shift(
                                -1,
                                -1,
                                bottom + body,
                            ),
                        );
                        wings.push(Wing::new(u / 3, v / 3, 6, Ribbon, Deck).shift(
                            -2,
                            -1,
                            bottom + body + penthouse,
                        ));
                    } else {
                        wings.push(
                            Wing::new(
                                a / core,
                                b / core,
                                h * 2 + if core == 3 { h / 3 } else { 0 },
                                shaft,
                                Deck,
                            )
                            .shift(0, 0, bottom),
                        );
                    }
                }
                1 => {
                    let u = 4 * a / 5;
                    let v = 3 * b / 4;
                    wings.push(Wing::new(u, v, h, Arcade, Deck));
                    wings.push(
                        Wing::new(u * 2 / 3, v * 2 / 3, h * 2 / 3, Arcade, Deck).shift(-1, -2, h),
                    );
                }
                2 if shop => wings.push(Wing::new(a - 1, 3 * b / 5, h * 3 / 2, Arcade, Deck)),
                5 if shop => {
                    wings.push(Wing::new(a - 1, b / 2 - 1, h + 10, Hotel, Deck).shift(
                        0,
                        -b / 2,
                        0,
                    ));
                    wings.push(Wing::new(2 * a / 5, b / 2 - 1, h + 2, Hotel, Deck).shift(
                        -a / 2,
                        b / 2,
                        0,
                    ));
                }
                _ => {
                    for dir in [-1, 1] {
                        wings.push(
                            Wing::new(2 * a / 5, b - 1, h * 7 / 4 - dir * h / 5, Plaster, Deck)
                                .shift(dir * a / 2, 0, 0),
                        );
                    }
                }
            }
        }
        (Kind::Shop, 1) => {
            let (h, skin) = match style {
                0 => (14, RedBrick),
                1 => (11, Hotel),
                2 => (15, Brownstone),
                3 => (14, Ribbon),
                _ => (32, RedBrick),
            };
            wings.push(
                Wing::new(
                    if style <= 1 { a - 1 } else { a * 3 / 4 },
                    b * 3 / 4,
                    h,
                    skin,
                    Deck,
                )
                .shift(0, b / 6, 0),
            );
        }
        (Kind::Shop, 2) => {
            let h = 20 + 4 * span;
            let (u, v, height, skin) = match style {
                0 => (
                    a - 2,
                    4 * b / 5,
                    h + if span >= 2 { 6 } else { 17 },
                    RedBrick,
                ),
                1 => (
                    2 * a / 3,
                    4 * b / 5,
                    h * 3 / 2 + if w == d { 1 } else { -2 },
                    if w < d { Plaster } else { RedBrick },
                ),
                2 => (a - 1, b - 1, h + 13, Arcade),
                3 => (2 * a / 3, 2 * b / 3, h + 4, Ribbon),
                _ => (7 * a / 8, 4 * b / 5, h * 3 / 2, Hotel),
            };
            if skin == Ribbon && span >= 2 {
                wings.push(Wing::new(u, v, height - 5, skin, Deck));
                wings.push(Wing::new(3 * u / 4, 3 * v / 4, 13, skin, Deck).shift(
                    -1,
                    -1,
                    height - 1,
                ));
            } else if skin == Arcade && d >= 2 {
                let annex = b / 4;
                wings.push(Wing::new(u, annex, height / 2, skin, Deck).shift(0, annex - b, 0));
                wings.push(Wing::new(u, b - annex - 1, height, skin, Deck).shift(0, annex, 0));
            } else if style == 0 && w.max(d) > 1 {
                // Commercial streets are built from individual shop lots.
                let count = if w < d && w == 1 { 1 } else { w.max(d).min(3) };
                for j in 0..count {
                    let slot = 2 * j + 1 - count;
                    let facing = if j + 1 == count && count == 3 {
                        Plaster
                    } else {
                        RedBrick
                    };
                    let h = height + ((j + (seed % 3) as i32) % 3 - 1) * 3;
                    let (du, dv, da, db) = if w >= d {
                        (u / count - 1, v, slot * u / count, 0)
                    } else {
                        (u, v / count - 1, 0, slot * v / count)
                    };
                    wings.push(Wing::new(du, dv, h, facing, Deck).shift(da, db + (v - b) / 2, 0));
                }
            } else {
                wings.push(Wing::new(u, v, height, skin, Deck).shift(0, (v - b) / 2, 0));
            }
        }
        (Kind::Factory, 1..=3) => {
            let h = match l {
                1 => [12, 16, 14, 10],
                2 => [24, 18, 13, 28],
                _ => [40, 26, 18, 44],
            }[seed as usize % 4]
                + span
                - 1;
            let skin = if seed % 4 == 1 { Mill } else { Warehouse };
            let roof = if l >= 2 && seed % 4 == 2 {
                Deck
            } else {
                Northlight
            };
            wings.push(
                Wing::new(
                    if seed % 4 == 3 { a * 3 / 4 } else { a - 2 },
                    b * 4 / 5,
                    h,
                    skin,
                    roof,
                )
                .shift(0, -b / 8, 0),
            );
            if l >= 2 && seed.is_multiple_of(4) {
                wings.push(Wing::new(a / 2, b / 7, h / 2, Warehouse, Deck).shift(
                    -a / 2,
                    b - b / 7,
                    0,
                ));
            }
        }
        _ => return,
    }
    let base = if snow {
        SNOW
    } else if kind == Kind::Factory {
        0x736d5f
    } else if plaza {
        0x638253
    } else if kind == Kind::Shop {
        0x848179
    } else if yard {
        0x77a356
    } else {
        [0x788d5c, 0x788a57, 0x739757, 0x87975e][seed as usize % 4]
    };
    let corners = [
        s.point(-a, -b, 0),
        s.point(a, -b, 0),
        s.point(a, b, 0),
        s.point(-a, b, 0),
    ];
    s.p.poly(&corners, base);
    for i in 0..4 {
        let (x, y) = corners[i];
        let (u, v) = corners[(i + 1) % 4];
        s.p.line(x, y, u, v, mix(base, INK, 83));
    }
    if wings.len() == 1
        && (kind == Kind::Factory && w * d >= 4
            || kind == Kind::Home && w * d >= 6 && wings[0].cap != Hipped)
    {
        let body = &mut wings[0];
        let half = body.v / 2;
        body.v = (half - 1).max(3);
        body.b += half;
        // A low service wing closes the back of deep residential
        // terraces, leaving roof ridges only over the street houses.
        let service = kind == Kind::Home && body.cap == Pitched && l == 2;
        let back = Wing {
            skin: if service { Brownstone } else { body.skin },
            cap: if service { Deck } else { body.cap },
            b: body.b - 2 * half,
            h: if service {
                body.h + 2
            } else if body.skin == Brownstone {
                body.h - 3
            } else {
                body.h * 4 / 5
            },
            ..*body
        };
        wings.push(back);
    }
    // Resolve the final facade before projecting its footprint into the
    // courtyard. A converted terrace must not inherit a walk-up's stairs.
    for m in &mut wings {
        if kind == Kind::Home
            && (m.cap == Pitched
                || span >= 2
                    && l == 2
                    && (style == 1 || matches!(style, 0 | 4) && m.b >= 0)
                    && m.h >= 20)
        {
            m.cap = Pitched;
            m.h -= if m.h >= 26 { 2 } else { 1 };
            if m.skin != RedBrick || span >= 2 {
                m.skin = Sandstone;
            }
            m.bays = if w == 1 { d.clamp(2, 3) } else { w.max(d) };
        }
        if kind != Kind::Factory && m.z == 0 {
            s.courtyard(*m, a, b, base, kind == Kind::Home);
        }
    }
    if plaza {
        let (x1, y1) = s.point(a / 2, b / 2, 0);
        let (x2, y2) = s.point(a / 2, b - 1, 0);
        for i in -2..=2 {
            s.p.line(x1 + i, y1, x2 + i, y2, if snow { SNOW } else { 0xb8b097 });
        }
        for (u, v) in [(-a + 7, b - 6), (a - 6, b - 6), (-a + 5, 0)] {
            s.at(u, v, 0).shrub(4);
        }
    }
    wings.sort_unstable_by_key(|m| (m.z, s.point(m.a, m.b, 0).1));
    for mut m in wings {
        if kind == Kind::Shop && m.z == 0 && m.h >= 18 && l == 2 {
            m.h += if matches!(m.skin, RedBrick | Brownstone | Plaster) {
                9
            } else {
                4
            };
        }
        s.at(m.a, m.b, m.z).street_front(m, kind);
        if yard && m.b + m.v > 0 {
            s.garden_edge(m, a, b);
        }
    }
}

impl Plot<'_> {
    fn garden_edge(&mut self, m: Wing, w: i32, d: i32) {
        // Draw only the two foreground sides of this hedge. Its gates
        // stay on the street edge while the camera rotates.
        let front = if matches!(self.turn, 0 | 3) {
            d - 2
        } else {
            2 - d
        };
        let side = if self.turn < 2 { w - 2 } else { 2 - w };
        for (steps, along) in [(w - 2, true), (d - 2, false)] {
            for i in -steps..=steps {
                if along && front > 0 && m.entries().any(|a| (i - (m.a - m.u + a)).abs() < 4) {
                    continue;
                }
                let (x, y) = if along {
                    self.point(i, front, 0)
                } else {
                    self.point(side, i, 0)
                };
                let post = (i + steps) % 7 == 0 || i == steps;
                self.p
                    .rect(x, y - 3, 1, 4, if post { INK } else { 0x466038 });
                self.p.pixel(
                    x,
                    y - 4,
                    if self.snow {
                        SNOW
                    } else if post {
                        0xb2ab91
                    } else {
                        0x8fac50
                    },
                );
                if !post && i % 3 == 0 {
                    self.p.pixel(x, y - 2, 0x68883b);
                }
            }
        }
    }

    fn courtyard(&mut self, m: Wing, w: i32, d: i32, base: u32, homes: bool) {
        // Project the wall shadow into the available yard, clipping it
        // in map space so neighbouring parcels stay untouched.
        for (reach, shade) in [((m.h * 2 / 3).clamp(8, 21), 119), (4, 162)] {
            let (du, dv) = match self.turn {
                0 => (reach, 0),
                1 => (0, -reach),
                2 => (-reach, 0),
                _ => (0, reach),
            };
            let a = (m.a - m.u + du).clamp(-w + 1, w - 1);
            let b = (m.b - m.v + dv).clamp(-d + 1, d - 1);
            let c = (m.a + m.u + du).clamp(-w + 1, w - 1);
            let e = (m.b + m.v + dv).clamp(-d + 1, d - 1);
            let poly = [
                self.point(a, b, 0),
                self.point(c, b, 0),
                self.point(c, e, 0),
                self.point(a, e, 0),
            ];
            self.p.poly(&poly, mix(base, 0x1b3024, shade));
        }
        if !homes {
            return;
        }
        let front = m.b + m.v;
        let gap = d - front;
        let lo = m.a - m.u;
        let hi = m.a + m.u;
        if gap >= 3 && m.skin != Ribbon {
            // Flagstones follow the local grid. Draw a recessed joint
            // and a lit edge on each stone, leading up to the doorstep.
            let end = if m.skin == Brownstone && gap > 15 {
                front + 8
            } else {
                d
            };
            for entry in m.entries() {
                let a = lo + entry;
                let corners = [
                    self.point(a - 3, front, 0),
                    self.point(a + 3, front, 0),
                    self.point(a + 3, end, 0),
                    self.point(a - 3, end, 0),
                ];
                self.p.poly(&corners, 0x746e5d);
                for b in (front..end).step_by(4) {
                    let e = (b + 3).min(end);
                    let stone = [
                        self.point(a - 2, b, 0),
                        self.point(a + 2, b, 0),
                        self.point(a + 2, e, 0),
                        self.point(a - 2, e, 0),
                    ];
                    self.p.poly(&stone, if self.snow { SNOW } else { 0xb8ad96 });
                    let [(x, y), (u, v), ..] = stone;
                    self.p
                        .line(x, y, u, v, if self.snow { IVORY } else { 0xd5c7aa });
                }
            }
            if gap >= 6 && m.u >= 8 {
                for a in [lo + 2, hi - 2] {
                    let b = front + gap.min(10) / 2;
                    let (x, y) = self.point(a, b, 0);
                    self.p.ellipse(x + 1, y + 1, 4, 2, mix(base, INK, 94));
                    self.at(a, b, 0).shrub(if m.cap == Hipped { 4 } else { 3 });
                }
            }
        }
        if gap >= 5
            && matches!(m.skin, Plaster | RedBrick | Brownstone)
            && m.cap != Hipped
            && m.b >= 0
        {
            for a in lo..hi {
                if m.entries().any(|entry| (a - lo - entry).abs() <= 3) {
                    continue;
                }
                let (x, y) = self.point(a, d - 1, 0);
                self.p.rect(
                    x,
                    y - 2,
                    1,
                    3,
                    if (a - lo) % 3 == 0 {
                        INK
                    } else {
                        mix(base, INK, 122)
                    },
                );
                self.p
                    .pixel(x, y - 3, if self.snow { SNOW } else { 0x536634 });
            }
        }
        let side = m.a + m.u;
        if w - side >= 5 {
            for b in (m.b - m.v + 3..m.b + m.v - 1).step_by(17) {
                let (x, y) = self.point(side + 3, b, 0);
                self.p.ellipse(x, y, 3, 1, mix(base, INK, 123));
                self.at(side + 3, b, 0).shrub(2);
            }
        }
    }

    fn street_front(&mut self, m: Wing, kind: Kind) {
        let Wing { skin, cap, h, .. } = m;
        let (u, v) = if self.turn & 1 == 0 {
            (m.u, m.v)
        } else {
            (m.v, m.u)
        };
        let x = self.x + u - v;
        let y = self.y + (u + v) / 2;
        let ind = kind == Kind::Factory;
        let shop = kind == Kind::Shop;
        let street = shop && m.z == 0;
        let pal = match skin {
            Sandstone if self.seed % 3 == 1 => (0xddc4a1, 0x785f51, 0x9f392b),
            Sandstone if self.seed % 3 == 2 => (0xdac6ac, 0x806452, 0x9f392b),
            Sandstone => (0xe3d2b6, 0x84664e, 0x9f392b),
            RedBrick if cap == Hipped => (0xf0ddc0, 0xb3a384, 0xaf5835),
            RedBrick if shop && !self.seed.is_multiple_of(2) => (0x9c5639, 0x642f22, 0x705a4a),
            RedBrick => (0x96492f, 0x693125, 0x505564),
            Brownstone => (0x875d49, 0x513022, 0x5e5045),
            Plaster if shop => (0xd9c7a4, 0xa38b69, 0x535863),
            Plaster => (0xf3ead7, 0xc3b9a7, 0x505461),
            Ribbon if shop => (0xc2d3de, 0x7891a5, 0x526173),
            Ribbon => (0xb5c4d2, 0x61778b, 0x4d5966),
            Arcade => [
                (0x9bbcd0, 0x3e5972, 0x334960),
                (0x9ad0cd, 0x4e898a, 0x31545c),
                (0xaaa9ce, 0x666594, 0x44415f),
            ][self.seed as usize % 3],
            Hotel => (0xe3cca5, 0x725942, 0x745540),
            Mill => (0xbe8367, 0x825341, 0x82422e),
            Warehouse => [
                (0xb1b3af, 0x777b7f, 0x596671),
                (0xcebc9c, 0x8e744e, 0xc6bda4),
                (0xcec2a5, 0x89775c, 0xc9bda4),
                (0xabaeb3, 0x626d79, 0x747e82),
            ][self.seed as usize / 2 % 4],
        };
        let roof = if self.snow {
            SNOW
        } else if ind && self.seed.is_multiple_of(4) && self.seed % 3 == 1 {
            0xa35d41
        } else {
            pal.2
        };
        let courses = (h / if cap == Hipped || ind || (skin == Sandstone && h < 25) {
            7
        } else if skin == Ribbon && shop {
            4
        } else if matches!(skin, Ribbon | Hotel | Arcade) {
            5
        } else if shop {
            7
        } else {
            8
        })
        .max(1);
        let p = &mut self.p;
        for (dir, width, base) in [(-1, 2 * u, pal.0), (1, 2 * v, pal.1)] {
            let (end, rear) = (x + dir * width, y - width / 2);
            let edge = mix(base, INK, 98);
            let rim = mix(base, IVORY, 142);
            let pane = if dir < 0 { 0x506579 } else { 0x364353 };
            let full = matches!(skin, Arcade | Hotel);
            let glazing = skin == Arcade && h >= 30 && self.seed % 3 == 2 && street;
            // Reserve the ribbon for small setback pavilions. A tower
            // above a podium still needs its full stack of windows.
            let upper = skin == Arcade && m.z > 0 && h <= 26;
            let front = dir < 0 && self.turn == 0 || dir > 0 && self.turn == 3;
            let bay = match skin {
                Ribbon => 6,
                Arcade | Hotel => 5,
                Sandstone => {
                    if front {
                        6
                    } else {
                        7
                    }
                }
                Warehouse | Mill => 9,
                Plaster if !shop => {
                    if self.seed == 5 {
                        7
                    } else {
                        9
                    }
                }
                RedBrick if cap == Hipped => 8,
                Brownstone => 5,
                _ => 6,
            };
            p.poly(&[(x, y), (end, rear), (end, rear - h), (x, y - h)], base);
            for i in 1..width {
                let a = x + dir * i;
                let b = y - i / 2;
                let col = i / bay;
                if cap == Hipped {
                    p.rect(a, b - 6, 1, 6, if dir < 0 { 0x9b4730 } else { 0x702d20 });
                }
                let k = i % bay;
                let period = match skin {
                    Sandstone => 4,
                    Warehouse | Mill => 3,
                    _ => 7,
                };
                for z in (1..h - 1).step_by(period) {
                    let fleck = (i * 11 + z * 5) % 29;
                    if fleck < 3 || ind || skin == Sandstone && (front || fleck < 11) {
                        p.pixel(
                            a,
                            b - z,
                            if fleck == 1 {
                                rim
                            } else {
                                mix(base, edge, 132)
                            },
                        );
                    }
                }
                for floor in 0..courses {
                    let z = floor * h / courses;
                    let ht = (floor + 1) * h / courses - z;
                    let val = (self.seed ^ (floor * 349 + col * 47 + dir * 5) as u32)
                        .wrapping_mul(0x83d2e9ab);
                    let chance = match skin {
                        Ribbon if !shop && h > 20 => 19,
                        Ribbon => 0,
                        Mill | Warehouse => 4,
                        Arcade | Hotel => 29,
                        RedBrick if shop => 13,
                        Sandstone if !front && width >= 48 => 49,
                        Brownstone => 33,
                        RedBrick => 24,
                        _ => 29,
                    };
                    let lit = self.night && (val ^ (val >> 11)) % 100 < chance;
                    let glass = if lit {
                        LIGHT
                    } else if self.night {
                        INK
                    } else {
                        pane
                    };
                    let bottom = b - z - 2;
                    if glazing || upper {
                        // Deep lintels shade the glazing. Stagger the blinds
                        // between neighbouring bays and keep the top row cool.
                        let z = if upper { 1 } else { h / 2 };
                        let trim = if dir < 0 { 0x68648c } else { 0x39375a };
                        let pane = if dir < 0 { 0xafd1ef } else { 0x82aec8 };
                        let divider = k == 0;
                        let blind = (val >> 17) % 6;
                        let warm = self.night && blind < if dir > 0 { 4 } else { 2 };
                        let tint = if divider {
                            trim
                        } else if self.night {
                            if dir < 0 { 0x96b0d4 } else { 0x7284a3 }
                        } else if blind < 2 {
                            mix(pane, IVORY, 74)
                        } else {
                            pane
                        };
                        if floor == 0 {
                            p.rect(a, b - h + 1, 1, h - 1, trim);
                            let gallery = h - z;
                            let glass_height = if upper {
                                (gallery - 3).clamp(5, 10)
                            } else {
                                (gallery / 2).clamp(5, 9)
                            };
                            let head = b - h + 3;
                            let opening = if dir > 0 {
                                (glass_height - 2).max(4)
                            } else {
                                glass_height
                            };
                            p.rect(a, head, 1, opening, tint);
                            if !divider {
                                let shade = (blind % 3) as i32;
                                if warm {
                                    p.rect(a, head + 1 + shade, 1, opening - 1 - shade, LIGHT);
                                }
                                p.pixel(a, head, mix(trim, pane, 108));
                                p.pixel(a, head + opening / 2, mix(tint, IVORY, 122));
                            }
                            p.pixel(a, head - 1, mix(rim, trim, 98));
                            p.pixel(a, head + opening, edge);
                            p.pixel(a, head + opening + 1, mix(trim, IVORY, 65));
                            if !upper {
                                p.rect(
                                    a,
                                    b - z - 2,
                                    1,
                                    3,
                                    if dir < 0 { 0xa79ac1 } else { 0x827fa9 },
                                );
                                p.rect(a, b - z + 2, 1, z - 4, mix(base, INK, 74));
                                if dir < 0 {
                                    p.rect(
                                        a,
                                        b - z + 3,
                                        1,
                                        (z / 2).max(3),
                                        if divider {
                                            trim
                                        } else if self.night {
                                            0x869acc
                                        } else {
                                            0xb0d1ea
                                        },
                                    );
                                    p.rect(
                                        a,
                                        b - 5,
                                        1,
                                        3,
                                        if divider {
                                            INK
                                        } else if lit {
                                            LIGHT
                                        } else {
                                            pane
                                        },
                                    );
                                }
                                p.pixel(a, b - z + 1, rim);
                            }
                        }
                    } else if skin == Ribbon {
                        let glass = if dir < 0 {
                            if val % 4 == 1 { 0x7894ad } else { 0x607e9c }
                        } else if val % 4 == 1 {
                            0x4c6580
                        } else {
                            0x425871
                        };
                        p.rect(a, b - z - ht + 1, 1, ht - 2, glass);
                        if lit && k >= 2 {
                            p.rect(a, b - z - ht + 1, 1, 2, LIGHT);
                        }
                        if shop && m.z == 0 && h > 17 && z == 0 && i < 13 {
                            p.rect(
                                a,
                                b - 4,
                                1,
                                2,
                                [0xc96f54, 0xcb956e, 0xdd7593][self.seed as usize % 3],
                            );
                        }
                        p.pixel(a, b - z - 1, edge);
                    } else if cap == Hipped {
                        if front && (2..=6).contains(&k) && i < width - 1 {
                            p.rect(a, bottom - 4, 1, 6, 0xc5b294);
                            p.rect(
                                a,
                                bottom - 3,
                                1,
                                4,
                                if k == 2 || k == 6 { edge } else { glass },
                            );
                            p.pixel(a, bottom + 1, IVORY);
                        }
                        if front && floor == 1 {
                            p.pixel(a, b - z, 0x864433);
                            p.pixel(a, b - z - 1, 0xe5caa5);
                        }
                        if !front && floor == 0 {
                            // Small ventilators above a dark brick skirt.
                            if i % 13 < 3 && i > 3 {
                                p.rect(a, b - 5, 1, 2, mix(base, INK, 165));
                            }
                            p.pixel(a, b - 6, 0x9b6041);
                        }
                    } else if skin == Sandstone {
                        // The street elevation has low punched openings, a broad
                        // band of dressed stone and dark brick at the base.
                        let ground = floor == 0;
                        let mortar = mix(base, INK, if front { 82 } else { 120 });
                        if ground {
                            p.rect(a, b - 2, 1, 2, if (i / 3) % 3 == 1 { mortar } else { edge });
                            p.pixel(a, b - 3, mix(base, IVORY, 85));
                        }
                        if !front && floor == 1 {
                            p.rect(a, b - z - ht + 2, 1, ht - 3, mix(base, INK, 53));
                        }
                        // A continuous run of deep bays on the long elevation
                        // contrasts with the sparse small openings in the gable end.
                        let glazed = ground
                            || floor == 1
                                && h >= 27
                                && (!front || width > 35)
                                && (col + 1) % 4 != 0;
                        if !glazed && front {
                            // Offset mortar joints and sparse brick repairs
                            // break up the blank band below each gable.
                            let ashlar = mix(base, INK, 67);
                            if (i + 3 * floor) % 9 == 0 {
                                p.rect(a, b - z - ht + 3, 1, (ht - 5).max(1), ashlar);
                            }
                            if (i + z) % 11 < 3 {
                                p.pixel(a, b - z - ht / 2, mix(base, IVORY, 122));
                            }
                        }
                        if glazed && (2..=if front { 4 } else { 5 }).contains(&k) && i < width - 1 {
                            let top = bottom - ht + 4;
                            p.rect(a, top - 1, 1, ht - 3, mortar);
                            p.rect(
                                a,
                                top,
                                1,
                                (ht - 5).clamp(2, 4),
                                if lit {
                                    LIGHT
                                } else if front {
                                    0x334557
                                } else {
                                    0x353b44
                                },
                            );
                            if k == 2 && !lit {
                                p.pixel(a, top, 0x81919b);
                            }
                            if !front && k == 4 {
                                p.rect(a, top, 1, (ht - 5).clamp(2, 4), mix(base, INK, 148));
                            }
                            p.pixel(a, bottom, mix(base, IVORY, 95));
                        }
                        if k == 0 && col % 4 == 0 && floor < 2 {
                            p.rect(a, b - z - ht + 2, 1, ht - 3, mix(base, INK, 72));
                        }
                    } else if skin == Brownstone && front && !shop {
                        // Flush brick piers frame a pair of recessed sash
                        // windows. Only the opening is luminous at night.
                        if (1..=3).contains(&k) && i < width - 1 {
                            let lintel = b - z - ht + 2;
                            p.rect(a, lintel, 1, ht - 2, mix(base, INK, 125));
                            p.rect(a, lintel + 1, 1, ht - 4, if lit { LIGHT } else { pane });
                            p.pixel(a, lintel + ht / 2, mix(base, INK, 97));
                            p.pixel(a, b - z - 1, mix(base, IVORY, 123));
                        }
                        if k == 0 && col % 3 == 0 {
                            p.rect(a, b - z - ht, 1, ht, mix(base, INK, 86));
                        }
                    } else if skin == Brownstone && !front && !shop {
                        let pier = i % 19;
                        if pier < 2 && width > 36 {
                            p.rect(
                                a,
                                b - z - ht + 1,
                                1,
                                ht - 1,
                                if pier == 0 {
                                    edge
                                } else {
                                    mix(base, IVORY, 54)
                                },
                            );
                        }
                        if width >= 30
                            && (2..=4).contains(&k)
                            && i < width - 1
                            && (floor > 0 || col % 3 != 0)
                        {
                            p.rect(a, bottom - ht + 3, 1, ht - 2, mix(base, INK, 148));
                            p.rect(a, bottom - ht + 4, 1, ht - 4, glass);
                            p.pixel(a, bottom + 1, mix(base, IVORY, 86));
                        }
                    } else if full && z + 12 >= h {
                        let c = if k == 0 {
                            edge
                        } else if lit && k != 1 {
                            LIGHT
                        } else if self.night {
                            if dir < 0 { 0x7994ab } else { 0x455568 }
                        } else if dir < 0 {
                            0xb6e2f3
                        } else {
                            0x77acbf
                        };
                        p.rect(a, b - z - ht + 1, 1, ht, c);
                        p.pixel(a, b - z - ht + 1, rim);
                    } else if ind {
                        if floor == 0 {
                            p.rect(a, b - 2, 1, 2, if i % 4 < 2 { 0x4b4236 } else { 0xf3be4f });
                            if front && i % 22 > 8 {
                                p.rect(a, b - 6, 1, 5, if i % 22 == 9 { INK } else { edge });
                            }
                        } else if k > 2 {
                            p.rect(a, bottom - 2, 1, 3, glass);
                            p.pixel(a, bottom - 3, rim);
                        }
                    } else if floor == 0 && street {
                        let c = if k == 0 {
                            INK
                        } else if lit && k % 2 == 1 {
                            LIGHT
                        } else {
                            0x5e7c8f
                        };
                        p.rect(a, b - ht + 1, 1, ht - 1, c);
                        let stripe =
                            [0xc66b4b, 0x34817e, 0xe18a97, 0xdbbd6e][self.seed as usize % 4];
                        p.rect(a, b - ht, 1, 2, if i % 9 < 6 { stripe } else { IVORY });
                    } else if (2..=4).contains(&k) && i < width - 1 {
                        if !shop
                            && ((val >> 13) % 9 == 1 || skin == Plaster && !front && col % 4 == 3)
                        {
                            p.pixel(a, bottom + 1, mix(base, edge, 83));
                            continue;
                        }
                        let glass = if !lit && !self.night && (val >> 15) % 3 == 1 {
                            mix(glass, INK, 126)
                        } else {
                            glass
                        };
                        p.rect(
                            a,
                            bottom - ht + 4,
                            1,
                            if lit { (ht - 3).min(3) } else { ht - 3 },
                            glass,
                        );
                        p.pixel(a, bottom + 1, rim);
                        if ht > 6 {
                            p.pixel(a, bottom - ht + 3, edge);
                            p.pixel(a, bottom - ht + 5, if lit { 0xeabf85 } else { 0x8f9da4 });
                        }
                    }
                    if (skin == RedBrick && cap == Deck || skin == Brownstone && shop)
                        && k == 0
                        && col % 2 == 0
                        && z > 0
                        && (front || shop)
                    {
                        p.rect(a, b - z - ht + 1, 1, ht, if dir < 0 { rim } else { edge });
                    }
                }
                if shop && full {
                    p.rect(a, b - h + 1, 1, 2, rim);
                }
            }
            if !shop && !ind && skin != Ribbon {
                p.line(x, y - 1, end, rear - 1, mix(base, INK, 133));
            }
            p.line(x, y, end, rear, INK);
            p.line(end, rear, end, rear - h, INK);
            p.line(x, y - h, end, rear - h, rim);
            if cap == Pitched && skin == Sandstone {
                for f in 1..courses {
                    let z = h * f / courses;
                    p.line(
                        x,
                        y - z - 1,
                        end,
                        rear - z - 1,
                        mix(base, INK, if front { 44 } else { 101 }),
                    );
                    p.line(
                        x,
                        y - z,
                        end,
                        rear - z,
                        mix(base, INK, if front { 93 } else { 150 }),
                    );
                    p.line(x, y - z + 1, end, rear - z + 1, mix(base, IVORY, 104));
                }
                p.line(x, y - h + 1, end, rear - h + 1, mix(base, INK, 146));
                p.line(x, y - h + 2, end, rear - h + 2, mix(base, INK, 93));
                if !front {
                    // Recess the wall immediately below the overhanging tiles.
                    p.line(x, y - h + 3, end, rear - h + 3, mix(base, INK, 86));
                    p.line(x, y - h + 4, end, rear - h + 4, mix(base, IVORY, 96));
                }
            }
            if street && cap == Deck {
                let stone = if dir < 0 { 0xe4d8bb } else { 0xb1a189 };
                p.line(x, y - 1, end, rear - 1, stone);
                p.line(x, y - 2, end, rear - 2, mix(stone, INK, 78));
                if full && !glazing && h >= 17 {
                    let sill = y - h + 12;
                    p.line(x, sill, end, sill - width / 2, mix(base, INK, 135));
                    p.line(x, sill + 1, end, sill + 1 - width / 2, rim);
                }
            }
            if cap == Deck && (skin == Plaster || skin == RedBrick) && h >= 18 {
                // Deep cornice with a cast shadow over the upper-storey windows.
                p.line(x, y - h + 2, end, rear - h + 2, mix(base, INK, 146));
                p.line(x, y - h + 1, end, rear - h + 1, rim);
                if shop && skin == RedBrick && h >= 36 {
                    // A light stone shopfront beneath the masonry floors.
                    for i in 1..width {
                        let xx = x + dir * i;
                        let yy = y - i / 2;
                        if i % 7 < 2 {
                            p.rect(xx, yy - 9, 1, 7, if dir < 0 { 0xe1d4ba } else { 0x87715f });
                        }
                        p.rect(xx, yy - 11, 1, 2, rim);
                    }
                }
                if skin == RedBrick {
                    for f in 1..courses {
                        let z = h * f / courses;
                        p.line(x, y - z, end, rear - z, mix(base, IVORY, 144));
                    }
                }
                if front && skin == Plaster && !shop {
                    // A wrought iron gallery projects above a raised stone plinth.
                    for i in 1..width {
                        let a = x + dir * i;
                        let b = y - i / 2;
                        p.rect(a, b - 2, 1, 2, edge);
                        if (i + 3) % 18 < 14 {
                            p.pixel(a, b - 8, INK);
                            if i % 2 == 0 {
                                p.rect(a, b - 11, 1, 3, edge);
                            }
                            p.pixel(a, b - 11, INK);
                        }
                    }
                }
            }
            if front && matches!(skin, RedBrick | Brownstone) && h >= 19 {
                let stone = mix(
                    base,
                    IVORY,
                    if !shop && skin == Brownstone { 76 } else { 178 },
                );
                p.line(x, y - h + 2, end, rear - h + 2, stone);
                p.line(x, y - 7, end, rear - 7, stone);
            }
            if self.night && street && !glazing && front && width >= 14 {
                let neon = [0xc96091, 0x78d5da, 0x9483ce, 0x78d5da, 0xc96091, 0xffb865]
                    [(self.seed as usize + u as usize / 4 + v as usize) % 6];
                let a = x + dir * (width / 3).clamp(6, 14);
                if h > 18 {
                    p.rect(a - 4, y - 21, 10, 11, mix(base, neon, 126));
                    p.rect(a - 2, y - 23, 6, 15, mix(base, neon, 220));
                    p.rect(a - 1, y - 22, 4, 13, neon);
                    for dy in [0, 5, 9] {
                        p.rect(a, y - 22 + dy, 2, 2, if dy == 5 { 0xffd693 } else { IVORY });
                    }
                } else {
                    p.rect(a - 7, y - 11, 11, 5, mix(neon, IVORY, 88));
                    p.rect(a - 6, y - 10, 9, 3, neon);
                }
            }
            if front && !ind && !shop && skin != Ribbon {
                for entry in m.entries() {
                    let i = if dir < 0 { width - entry } else { entry };
                    // Recover the half-row discarded when the wing origin
                    // was projected. Round once, exactly as for the path.
                    let half_row = (m.a + m.b).rem_euclid(2);
                    let a = x + dir * i;
                    let b = self.y + (u + v - i + half_row).div_euclid(2);
                    let rise = if skin == Brownstone { 3 } else { 0 };
                    p.rect(a - 2, b - rise - 7, 5, 7, edge);
                    p.rect(a - 1, b - rise - 6, 3, 6, 0x543a37);
                    p.rect(a - 2, b - rise - 8, 5, 1, rim);
                    p.pixel(a + 1, b - rise - 3, 0xf9ce78);
                    if skin == Brownstone {
                        // Stone stoop. Each tread projects a pixel further
                        // towards the street and drops below the previous one.
                        for j in 0..=5 {
                            let ax = a + dir * j;
                            let by = b - rise + j;
                            p.line(ax - 3, by + 1 + dir, ax + 3, by + 1 - dir, 0x73685c);
                            p.line(ax - 3, by + dir, ax + 3, by - dir, 0xb8aa94);
                        }
                        for side in [-1, 1] {
                            let xx = a + side * 3;
                            let yy = b - rise - side * dir;
                            p.line(xx, yy - 4, xx + dir * 5, yy + 1, INK);
                            p.rect(xx + dir * 5, yy + 1, 1, 5, INK);
                        }
                    }
                }
            }
        }
        let z = self.y - h;
        let (left, top, right, foot) = (
            (self.x - u - v, y - u - h),
            (self.x - u + v, z - (u + v + 1) / 2),
            (self.x + u + v, y - v - h),
            (x, y - h),
        );
        p.poly(&[left, top, right, foot], roof);
        for e in [left, right] {
            p.line(top.0, top.1, e.0, e.1, INK);
            p.line(x, y - h, e.0, e.1, mix(roof, IVORY, 87));
        }
        match cap {
            Deck => {
                if skin == Ribbon && shop {
                    for (a, b) in [left, right] {
                        let border = if a < x { 0xd9e5ec } else { 0x9fb2c0 };
                        p.line(a, b, x, y - h, border);
                        p.line(a, b + 1, x, y - h + 1, mix(border, INK, 81));
                    }
                    if m.z > 0 && u.min(v) <= 6 && h > 10 {
                        for i in [-2, 1] {
                            p.rect(self.x + i, z - 4, 3, 5, 0x77858f);
                            p.rect(self.x + i, z - 5, 3, 2, 0xc0caca);
                        }
                    }
                }
                if !shop && matches!(skin, Brownstone | Plaster | RedBrick) {
                    let spacing = if skin == Brownstone { 18 } else { 23 };
                    for i in (4..2 * u - 2).step_by(spacing) {
                        let a = left.0 + i + 3;
                        let b = left.1 + i / 2 - 2;
                        p.line(a, b, a + 5, b + 2, mix(roof, INK, 159));
                        p.rect(
                            a - 1,
                            b - 6,
                            3,
                            7,
                            if skin == Brownstone {
                                0x77716b
                            } else {
                                0x775644
                            },
                        );
                        p.rect(a - 1, b - 5, 1, 6, 0xa89983);
                        p.rect(a - 2, b - 7, 5, 2, INK);
                        p.rect(a - 1, b - 7, 3, 1, mix(roof, IVORY, 112));
                    }
                }
                if v.min(u) >= 8 {
                    let bevel = mix(roof, IVORY, if shop { 139 } else { 65 });
                    let curb = [
                        (left.0 + 4, left.1 - 1),
                        (top.0, top.1 + 1),
                        (right.0 - 4, right.1 - 1),
                        (foot.0, foot.1 - 3),
                    ];
                    for j in 0..4 {
                        let (a, b) = curb[j];
                        let (c, d) = curb[(j + 1) % 4];
                        if shop && j >= 2 {
                            p.line(a, b + 2, c, d + 2, mix(roof, INK, 145));
                            p.line(a, b + 1, c, d + 1, mix(roof, IVORY, 49));
                        }
                        p.line(a, b, c, d, if j < 2 { mix(roof, INK, 85) } else { bevel });
                    }
                }
                if shop
                    && matches!(skin, Plaster | RedBrick)
                    && u.min(v) >= 9
                    && self.seed.is_multiple_of(5)
                {
                    let a = left.0 + 6;
                    let b = left.1 + 2;
                    let color = if self.seed % 2 == 1 {
                        0xb2452c
                    } else {
                        0x365646
                    };
                    p.rect(a, b - 9, 1, 10, INK);
                    p.rect(a + 9, b - 5, 1, 11, INK);
                    for i in 0..10 {
                        let y = b - 9 + i / 2;
                        p.rect(a + i, y, 1, 6, INK);
                        p.rect(a + i, y + 1, 1, 4, color);
                        if i % 3 != 0 {
                            p.pixel(a + i, y + 2, if self.night { LIGHT } else { IVORY });
                        }
                    }
                }
                let count = 1 + (u + v) / 44;
                for i in 0..count {
                    let f = 2 * i + 1 - count;
                    let a = self.x + f * (u - v) / count;
                    let b = z + f * (u + v) / (2 * count);
                    if v.min(u) > 6 {
                        p.rect(a - 5, b - 5, 6, 6, mix(roof, INK, 104));
                        p.rect(a - 5, b - 5, 6, 1, 0xbabbbc);
                        p.rect(a + 5, b - 4, 1, 4, 0x88898b);
                        p.rect(a + 4, b - 5, 3, 1, 0xceccbf);
                    }
                }
                if street && matches!(skin, Arcade | Hotel | Ribbon) && u.min(v) > 7 {
                    if u.min(v) > 10 {
                        for dir in [-1, 1] {
                            let (a, b) = (self.x + dir * (u + v) / 3, z + dir * (u - v) / 6);
                            p.rect(a - 2, b - 4, 5, 5, mix(roof, INK, 122));
                            p.rect(a - 2, b - 5, 5, 2, mix(roof, IVORY, 144));
                            p.rect(a - 1, b - 3, 2, 3, mix(roof, IVORY, 64));
                        }
                    }
                    p.rect(
                        self.x - 9,
                        z + 3,
                        18,
                        2,
                        [0xe28852, 0xe1be4c, 0xda698e][self.seed as usize % 3],
                    );
                    self.at(0, 0, h + 2).vent();
                }
            }
            Hipped => {
                // Four planes meet a short ridge, with paired flues on the party wall.
                let ridge = u.min(v);
                let crown = |ax: i32, ay: i32| (self.x + ax - ay, z + (ax + ay) / 2 - 7);
                let (ru, rv) = (u - ridge, v - ridge);
                let a = crown(-ru, -rv);
                let b = crown(ru, rv);
                let e = crown(-ru, rv);
                let f = crown(ru, -rv);
                for (shape, tint) in [
                    ([left, top, a, e], 0xb36140),
                    ([right, top, a, f], 0x9a422c),
                    ([left, foot, b, e], 0xbd714b),
                    ([right, foot, b, f], 0xa65333),
                ] {
                    p.poly(&shape, if self.snow { SNOW } else { tint });
                }
                for (start, end) in [(left, e), (right, f), (foot, b), (top, a), (a, e), (a, f)] {
                    p.line(
                        start.0,
                        start.1,
                        end.0,
                        end.1,
                        if self.snow { 0xc9d7e5 } else { 0x8f4634 },
                    );
                }
                for dx in [-2, 1] {
                    p.rect(self.x + dx, z - 13, 3, 6, 0x6d3621);
                    p.rect(self.x + dx, z - 15, 3, 3, INK);
                    p.rect(self.x + dx, z - 15, 2, 2, 0xbf7757);
                }
                for e in [left, right] {
                    p.line(e.0, e.1, foot.0, foot.1, 0x78432c);
                    p.line(e.0, e.1 + 1, foot.0, foot.1 + 1, mix(pal.1, INK, 112));
                }
            }
            Pitched => self.terrace_roofs(m, pal),
            Northlight => {
                let count = (u / 14).clamp(2, 4);
                for i in 0..count {
                    let (a, b) = (2 * u * i / count, 2 * u * (i + 1) / count);
                    let (near, far) = ((left.0 + a, left.1 + a / 2), (left.0 + b, left.1 + b / 2));
                    let r = 6 + (self.seed % 3) as i32;
                    let peak = (far.0, far.1 - r - 2);
                    let end = (peak.0 + 2 * v, peak.1 - v);
                    p.poly(&[near, far, peak], mix(roof, INK, 42));
                    p.poly(&[near, (near.0 + 2 * v, near.1 - v), end, peak], roof);
                    p.poly(
                        &[far, peak, end, (end.0, far.1 - v)],
                        if self.night { 0x45505a } else { 0x60768a },
                    );
                    for t in (1..2 * v).step_by(5) {
                        p.line(
                            peak.0 + t,
                            peak.1 - t / 2,
                            peak.0 + t,
                            far.1 - t / 2,
                            if self.night { 0x657385 } else { 0x8695a2 },
                        );
                    }
                    p.line(near.0, near.1, peak.0, peak.1, mix(roof, IVORY, 85));
                    p.line(peak.0, peak.1, end.0, end.1, 0x47566a);
                }
                if self.seed % 4 != 2 && (h > 16 || self.seed % 3 == 1) {
                    self.at(m.u / 2, -m.v / 2, h + 1).stack(23 + h / 2, false);
                }
            }
        }
    }
    // Each party wall has its own gable, so a row remains legible even
    // when viewed nearly end-on. Chimney pots sit along the near ridges.
    fn terrace_roofs(&mut self, m: Wing, pal: (u32, u32, u32)) {
        let sign = if matches!(self.turn, 0 | 3) { 1 } else { -1 };
        let step = if self.turn < 2 { 1 } else { -1 };
        let rise = (8 + m.u / m.bays / 3).min(11);
        let roof = [0xb24d35, 0x902619, 0xbe5d38, 0x871e19, 0xc2794e, 0xa53728];
        for j in 0..m.bays {
            let a = step * (-m.u + 2 * m.u * j / m.bays);
            let b = step * (-m.u + 2 * m.u * (j + 1) / m.bays);
            let mid = (a + b) / 2;
            let near = sign * m.v;
            let l = self.point(a, near, m.h);
            let r = self.point(b, near, m.h);
            let back_l = self.point(a, -near, m.h);
            let back_r = self.point(b, -near, m.h);
            let q = self.point(mid, near, m.h + rise);
            let rear = self.point(mid, -near, m.h + rise);
            let base = roof[(self.seed as usize
                + (if step == 1 { j } else { m.bays - 1 - j }) as usize)
                % roof.len()];
            let (light, shade) = if self.snow {
                (SNOW, 0xbaced1)
            } else {
                (mix(base, IVORY, 46), mix(base, 0x6a1b14, 45))
            };
            let p = &mut self.p;
            p.poly(&[l, back_l, rear, q], light);
            p.poly(&[q, rear, back_r, r], shade);
            let endwall = if l.0 < r.0 { pal.0 } else { pal.1 };
            let tint = mix(endwall, base, if j % 2 == 0 { 18 } else { 34 });
            p.poly(&[l, q, r], tint);
            if m.skin == Sandstone && (l.0 - r.0).abs() > 7 {
                // Dressed stone is keyed into each party wall, with a
                // narrow recessed attic vent under the ridge.
                let seam = mix(endwall, INK, 76);
                p.line(l.0, l.1, l.0, l.1 + m.h.min(13), seam);
                p.line(q.0 - 1, q.1 + 4, q.0 + 1, q.1 + 4, mix(tint, INK, 83));
                p.pixel(q.0, q.1 + 5, mix(tint, INK, 116));
                p.line(l.0, l.1 + 1, r.0, r.1 + 1, mix(endwall, IVORY, 97));
                p.line(l.0, l.1 + 2, r.0, r.1 + 2, seam);
            }
            p.line(l.0, l.1, q.0, q.1, mix(base, INK, 158));
            p.line(q.0, q.1, r.0, r.1, mix(base, INK, 76));
            p.line(l.0, l.1, r.0, r.1, 0x836552);
            // Ridge tiles have a dark back edge. A narrow projecting
            // fascia casts a continuous shadow across the long elevation.
            let ridge = if self.snow {
                0xb0c6d8
            } else {
                mix(base, INK, 177)
            };
            p.line(q.0, q.1, rear.0, rear.1, ridge);
            p.line(q.0, q.1 + 1, rear.0, rear.1 + 1, mix(light, IVORY, 43));
            p.line(rear.0, rear.1, back_r.0, back_r.1, INK);
            p.line(r.0, r.1 - 1, back_r.0, back_r.1 - 1, mix(shade, INK, 114));
            p.line(r.0, r.1, back_r.0, back_r.1, 0x442b29);
            if j == 0 {
                p.line(l.0, l.1, back_l.0, back_l.1, INK);
                p.line(back_l.0, back_l.1, rear.0, rear.1, INK);
            }
            // Tile seams fade toward the eaves. The stacks sit slightly
            // back from the gable so they never conceal the attic vents.
            if !self.snow {
                let d = (rear.0 - q.0).abs();
                let way = (rear.0 - q.0).signum();
                for run in (3..d - 2).step_by(6) {
                    let px = q.0 + way * run;
                    let py = q.1 + (rear.1 - q.1) * run / d;
                    p.pixel(px, py + 2, mix(shade, light, 86));
                    p.pixel(px + way, py + 2, mix(shade, INK, 29));
                }
            }
            let (x, y) = (q.0 + (rear.0 - q.0) / 18, q.1 + (rear.1 - q.1) / 18);
            let z = y - 9 - j.rem_euclid(2);
            p.rect(x - 2, z, 5, y - z + 4, 0x643e30);
            p.rect(x - 2, z, 2, y - z + 3, 0x90563b);
            p.rect(x - 3, z - 1, 6, 2, INK);
            p.rect(x - 2, z - 1, 4, 1, 0x87503b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangular_blocks_respect_their_stamps_when_rotated() {
        let blank = 0x1000000;
        let mut p = Canvas::new(273, 301);
        for kind in [Kind::Home, Kind::Shop, Kind::Factory] {
            for level in 1..=3 {
                for seed in 0..12 {
                    for turn in 0..4 {
                        p.rgb.fill(blank);
                        block(&mut p, 136, 228, kind, level, 4, 2, seed, true, turn, false);
                        let pixels = p.rgb.chunks_exact(p.w as usize);
                        assert!(p.rgb.contains(&INK));
                        assert!(
                            pixels.enumerate().all(|(i, row)| {
                                let margin = if !(1..300).contains(&i) { row.len() } else { 1 };
                                row[..margin]
                                    .iter()
                                    .chain(&row[row.len() - margin..])
                                    .all(|&c| c == blank)
                            }),
                            "{kind:?} level {level}, variant {seed}, view {turn}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_shop_changes_with_weather_and_light() {
        let render = |night, snow| {
            let mut p = Canvas::new(148, 200);
            block(&mut p, 74, 150, Kind::Shop, 2, 2, 1, 7, night, 0, snow);
            p.rgb
        };
        let day = render(false, false);
        assert!(!day.contains(&LIGHT));
        assert!(render(true, false).contains(&LIGHT));
        assert!(render(false, true).contains(&SNOW));
    }
}
