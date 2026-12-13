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
                1 => wings.push(
                    Wing::new(3 * a / 4, 2 * b / 3, wall - 5, RedBrick, Pitched).shift(
                        -a / 6,
                        0,
                        0,
                    ),
                ),
                2 => wings.push(Wing::new(a - 2, 2 * b / 3, wall - 3, RedBrick, Deck).shift(
                    0,
                    -b / 6,
                    0,
                )),
                3 => wings.push(Wing::new(3 * a / 4, 3 * b / 4, wall - 2, Ribbon, Deck)),
                _ => wings.push(Wing::new(
                    5 * a / 6,
                    5 * b / 6,
                    wall + 3,
                    Sandstone,
                    Pitched,
                )),
            }
        }
        (Kind::Home, 2) => {
            let h = 20 + 4 * span;
            match style {
                0 => {
                    wings.push(Wing::new(a - 2, b * 4 / 5, h, Brownstone, Deck).shift(0, -b / 6, 0))
                }
                1 => {
                    wings.push(Wing::new(a - 1, b / 2, h + 3, RedBrick, Deck).shift(0, -b / 2, 0));
                    wings.push(Wing::new(a * 4 / 9, b / 2 - 1, h - 2, Plaster, Deck).shift(
                        -a / 2,
                        b / 2,
                        0,
                    ));
                }
                2 => wings.push(Wing::new(
                    5 * a / 6,
                    b - 1,
                    h + h / 3,
                    if seed.is_multiple_of(2) {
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
                    h + h / 4,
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
                        let body = 2 * h + 4;
                        let penthouse = h / 2;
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
                    h,
                    if seed.is_multiple_of(2) {
                        RedBrick
                    } else {
                        Plaster
                    },
                ),
                1 => (2 * a / 3, 4 * b / 5, h * 3 / 2, RedBrick),
                2 => (a - 1, b - 1, h - 3, Arcade),
                3 => (2 * a / 3, 2 * b / 3, h + 5, Ribbon),
                _ => (7 * a / 8, 4 * b / 5, h * 3 / 2, Hotel),
            };
            wings.push(Wing::new(u, v, height, skin, Deck).shift(0, (v - b) / 2, 0));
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
        0x6f7576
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
    if wings.len() == 1 && w * d >= if kind == Kind::Factory { 4 } else { 6 } {
        let body = &mut wings[0];
        let half = body.v / 2;
        body.v = (half - 1).max(3);
        body.b += half;
        let back = Wing {
            b: body.b - 2 * half,
            h: body.h * 4 / 5,
            ..*body
        };
        wings.push(back);
    }
    if kind == Kind::Home || plaza {
        for m in wings.iter().filter(|m| m.z == 0) {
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
        if kind == Kind::Home
            && (m.cap == Pitched || span >= 2 && l == 2 && matches!(style, 0 | 1 | 4) && m.h >= 20)
        {
            m.cap = Pitched;
            m.h -= if m.h >= 26 { 2 } else { 1 };
            if m.skin != RedBrick || span >= 2 {
                m.skin = Sandstone;
            }
            m.bays = w.max(d).max(2);
        }
        s.at(m.a, m.b, m.z).street_front(m, kind);
    }
    if yard {
        for sign in [-1, 1] {
            for i in 0..=28 {
                let (x, y) = (x + i * sign, y + 14 - i / 2);
                s.p.rect(x, y - 3, 1, 4, if i % 7 == 0 { INK } else { 0x607645 });
                s.p.pixel(x, y - 4, if snow { SNOW } else { 0x97b764 });
            }
        }
        for (u, v) in [(-9, 10), (12, -8), (10, 11)] {
            s.at(u, v, 0).shrub(4);
        }
    }
}

impl Plot<'_> {
    fn courtyard(&mut self, m: Wing, w: i32, d: i32, base: u32, homes: bool) {
        // Project the wall shadow into the available yard, clipping it
        // in map space so neighbouring parcels stay untouched.
        for (reach, shade) in [((m.h / 2).clamp(6, 16), 86), (3, 129)] {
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
        if gap >= 3 {
            let lo = m.a - m.u;
            let hi = m.a + m.u;
            let step = if m.skin == Brownstone { 12 } else { 20 };
            for a in (lo + step / 2..hi).step_by(step as usize) {
                for b in (front + 1..d).step_by(3) {
                    let (x, y) = self.point(a, b, 0);
                    self.p.line(
                        x - 2,
                        y - 1,
                        x + 2,
                        y + 1,
                        if self.snow { SNOW } else { 0xc5b9a0 },
                    );
                    self.p.line(x - 2, y, x + 2, y + 2, 0xa29681);
                }
            }
            if gap >= 6 {
                for a in [lo + 2, hi - 2] {
                    self.at(a, front + 3, 0).shrub(3);
                }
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
        let pal = match skin {
            Sandstone if self.seed % 3 == 1 => (0xddc4a1, 0x94735c, 0x9f392b),
            Sandstone if self.seed % 3 == 2 => (0xdac6ac, 0x8e7262, 0x9f392b),
            Sandstone => (0xe3d2b6, 0x97765a, 0x9f392b),
            RedBrick => (0xae6045, 0x774337, 0x565962),
            Brownstone if self.seed.is_multiple_of(3) => (0x9a6650, 0x613e31, 0x635548),
            Brownstone => (0xa09880, 0x675644, 0x62544a),
            Plaster => (0xece2cd, 0xb4a595, 0x575c65),
            Ribbon if shop => (0xc2d3de, 0x7891a5, 0x526173),
            Ribbon => (0xb5c4d2, 0x61778b, 0x4d5966),
            Arcade => [
                (0x9bbcd0, 0x3e5972, 0x334960),
                (0x9ad0cd, 0x4e898a, 0x31545c),
                (0xaaa9ce, 0x666594, 0x484563),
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
        let roof = if self.snow { SNOW } else { pal.2 };
        let courses = (h / if ind {
            7
        } else if skin == Ribbon && shop {
            4
        } else if matches!(skin, Ribbon | Hotel | Arcade) || shop {
            5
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
            let front = dir < 0 && self.turn == 0 || dir > 0 && self.turn == 3;
            let bay = match skin {
                Ribbon => 6,
                Arcade | Hotel => 5,
                Sandstone => {
                    if front {
                        8
                    } else {
                        6
                    }
                }
                Warehouse | Mill => 9,
                _ => 6,
            };
            p.poly(&[(x, y), (end, rear), (end, rear - h), (x, y - h)], base);
            for i in 1..width {
                let a = x + dir * i;
                let b = y - i / 2;
                let col = i / bay;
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
                        Ribbon => 0,
                        Mill | Warehouse => 5,
                        Arcade | Hotel => 48,
                        RedBrick | Brownstone => 22,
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
                    if skin == Ribbon {
                        p.rect(
                            a,
                            b - z - ht + 1,
                            1,
                            ht - 2,
                            if lit {
                                LIGHT
                            } else if dir < 0 {
                                if val % 4 == 1 { 0x7894ad } else { 0x607e9c }
                            } else if val % 4 == 1 {
                                0x4c6580
                            } else {
                                0x425871
                            },
                        );
                        p.pixel(a, b - z - 1, edge);
                    } else if skin == Sandstone && !front {
                        // Recessed side bays: every second pair shares a
                        // pier. Keep the courses behind the sills broken.
                        let pier = i % 12;
                        let reveal = mix(base, INK, 154);
                        if pier <= 1 {
                            p.rect(
                                a,
                                b - z - ht + 1,
                                1,
                                ht - 1,
                                if pier == 0 {
                                    edge
                                } else {
                                    mix(base, IVORY, 41)
                                },
                            );
                        }
                        if ((2..=5).contains(&k) && i < width - 1)
                            && (floor == 0 || floor == 1 && (col + 1) % 3 != 0 && h >= 23)
                        {
                            let lintel = bottom - ht + 3;
                            let trim = if k == 2 { reveal } else { edge };
                            p.rect(a, lintel, 1, ht - 2, trim);
                            p.rect(a, lintel + 1, 1, ht - 4, if lit { LIGHT } else { 0x41495a });
                            if k == 2 && !lit {
                                p.pixel(a, lintel + 1, 0x7a8d96);
                            }
                            p.pixel(a, bottom + 1, mix(base, IVORY, 83));
                        }
                        if floor > 0 && pier > 1 {
                            p.pixel(a, b - z - 1, edge);
                            p.pixel(a, b - z, mix(base, IVORY, 43));
                        }
                    } else if skin == Brownstone && !front && !shop {
                        let pier = i % 12;
                        if pier < 2 {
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
                        if width >= 22
                            && (3..=5).contains(&k)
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
                        } else if dir < 0 {
                            0xb6e2f3
                        } else {
                            0x77acbf
                        };
                        p.rect(a, b - z - ht + 1, 1, ht, c);
                        p.pixel(a, b - z - ht + 1, rim);
                    } else if ind {
                        if floor == 0 {
                            p.pixel(a, b - 1, if i % 4 < 2 { 0x4b4236 } else { 0xf3be4f });
                            if front && i % 22 > 8 {
                                p.rect(a, b - 6, 1, 5, if i % 22 == 9 { INK } else { edge });
                            }
                        } else if k > 2 {
                            p.rect(a, bottom - 2, 1, 3, glass);
                            p.pixel(a, bottom - 3, rim);
                        }
                    } else if floor == 0 && shop {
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
                        if !shop && (val >> 13) % 9 == 1 {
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
                    if matches!(skin, RedBrick | Brownstone) && k == 0 && z > 0 && (front || shop) {
                        p.rect(a, b - z - ht + 1, 1, ht, if dir < 0 { rim } else { edge });
                    }
                }
                if shop && full {
                    p.rect(a, b - h + 1, 1, 2, rim);
                }
            }
            p.line(x, y, end, rear, INK);
            p.line(end, rear, end, rear - h, INK);
            p.line(x, y - h, end, rear - h, rim);
            if cap == Pitched && skin == Sandstone {
                for f in 1..courses {
                    let z = h * f / courses;
                    p.line(x, y - z, end, rear - z, mix(base, INK, 113));
                    p.line(x, y - z + 1, end, rear - z + 1, mix(base, IVORY, 65));
                }
                p.line(x, y - h + 2, end, rear - h + 2, mix(base, INK, 93));
            }
            if shop && cap == Deck {
                let stone = if dir < 0 { 0xe4d8bb } else { 0xb1a189 };
                p.line(x, y - 1, end, rear - 1, stone);
                p.line(x, y - 2, end, rear - 2, mix(stone, INK, 78));
                if full && h >= 17 {
                    let sill = y - h + 12;
                    p.line(x, sill, end, sill - width / 2, mix(base, INK, 135));
                    p.line(x, sill + 1, end, sill + 1 - width / 2, rim);
                }
            }
            if front && matches!(skin, RedBrick | Brownstone) && h >= 19 {
                let stone = mix(base, IVORY, 178);
                p.line(x, y - h + 2, end, rear - h + 2, stone);
                p.line(x, y - 7, end, rear - 7, stone);
            }
            if self.night && shop && front && width >= 14 {
                let neon = [0x78d5da, 0xc96091, 0x9483ce, 0x78d5da][self.seed as usize % 4];
                let a = x + dir * 6;
                if h > 18 {
                    p.rect(a - 3, y - 22, 7, 13, mix(base, neon, 94));
                    p.rect(a - 1, y - 23, 4, 15, mix(base, neon, 175));
                    p.rect(a, y - 22, 2, 12, neon);
                    for dy in [0, 5, 9] {
                        p.pixel(a, y - 22 + dy, IVORY);
                    }
                } else {
                    p.rect(a - 6, y - 10, 8, 2, neon);
                }
            }
            if front && !ind && !shop && skin != Ribbon {
                let step = if skin == Brownstone { 12 } else { 20 };
                for i in (step / 2..width - 3).step_by(step as usize) {
                    let (a, b) = (x + dir * i, y - i / 2);
                    p.rect(a - 2, b - 7, 5, 7, edge);
                    p.rect(a - 1, b - 6, 3, 6, 0x543a37);
                    p.rect(a - 2, b - 8, 5, 1, rim);
                    p.pixel(a + 1, b - 3, 0xf9ce78);
                    if skin == Brownstone {
                        for j in 0..4 {
                            p.line(
                                a - 2 + dir * j,
                                b + j / 2,
                                a + 2 + dir * j,
                                b + j / 2 - dir,
                                0xa59885,
                            );
                        }
                        for dx in [-2, 2] {
                            p.line(a + dx, b - 2, a + dx + dir * 4, b + 2, INK);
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
                if shop && matches!(skin, Arcade | Hotel | Ribbon) {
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
            Pitched => self.terrace_roofs(m, pal),
            Northlight => {
                let count = (u / 10).clamp(2, 4);
                for i in 0..count {
                    let (a, b) = (2 * u * i / count, 2 * u * (i + 1) / count);
                    let (near, far) = ((left.0 + a, left.1 + a / 2), (left.0 + b, left.1 + b / 2));
                    let r = 8;
                    let peak = (far.0, far.1 - r);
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
                            if self.night { 0x68798b } else { 0x98a3a0 },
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
        let rise = if m.skin == RedBrick {
            7
        } else {
            (8 + m.u / m.bays / 3).min(12)
        };
        let roof = [0xb75535, 0xa6392b, 0xcc6842, 0x91291e, 0xc4794c, 0x9b392e];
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
                (mix(base, IVORY, 39), mix(base, 0x5f1c18, 50))
            };
            let p = &mut self.p;
            p.poly(&[l, back_l, rear, q], light);
            p.poly(&[q, rear, back_r, r], shade);
            let endwall = if l.0 < r.0 { pal.0 } else { pal.1 };
            let tint = mix(endwall, base, if j % 2 == 0 { 18 } else { 34 });
            p.poly(&[l, q, r], tint);
            if m.skin == Sandstone && (l.0 - r.0).abs() > 7 {
                p.line(q.0 - 1, q.1 + 4, q.0 + 1, q.1 + 4, mix(tint, INK, 83));
                p.pixel(q.0, q.1 + 5, mix(tint, INK, 116));
                p.line(l.0, l.1 + 1, r.0, r.1 + 1, mix(endwall, IVORY, 97));
            }
            p.line(l.0, l.1, q.0, q.1, mix(base, INK, 100));
            p.line(q.0, q.1, r.0, r.1, base);
            p.line(r.0, r.1, back_r.0, back_r.1, 0x693f33);
            p.line(l.0, l.1, r.0, r.1, 0x836552);
            p.line(q.0, q.1, rear.0, rear.1, mix(light, IVORY, 48));
            if j == 0 {
                p.line(l.0, l.1, back_l.0, back_l.1, INK);
            }
            let (x, y) = (q.0 + (rear.0 - q.0) / 8, q.1 + (rear.1 - q.1) / 8);
            p.rect(x - 2, y - 6, 4, 10, 0x683e31);
            p.rect(x - 2, y - 6, 1, 8, 0xa16347);
            p.rect(x - 3, y - 7, 6, 2, INK);
            p.rect(x - 2, y - 7, 4, 1, 0x83513e);
            if m.skin == RedBrick {
                p.rect(q.0 - 1, q.1 + 4, 3, 3, INK);
                p.pixel(q.0, q.1 + 5, if self.night { LIGHT } else { 0xc1c9cb });
            }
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
