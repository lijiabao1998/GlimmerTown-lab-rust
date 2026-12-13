//! The single-tile growth stages. Width, roof use and massing change before
//! a block is large enough to combine into a multi-lot high rise.
use super::*;

impl Plot<'_> {
    pub(super) fn residence(&mut self, n: i32, variant: u32) {
        let style = variant % 11;
        let wall = match variant / 13 % 6 {
            0 => Stone,
            1 | 2 => Brick,
            3 => White,
            _ => Cream,
        };
        if style < 8 {
            self.diamond(15, if self.snow { SNOW } else { 0xa9a590 });
        }
        if n >= 3 {
            self.house(14, 14, 13, Stone, Flat);
            self.at(0, 0, 13)
                .slab(11, 45 + (variant % 5) as i32 * 7, true);
        } else if style < 3 {
            // Joined English street frontage with a recessed terrace.
            let h = if n == 1 { 18 } else { 28 };
            self.house(15, 12, h, if style == 0 { Brick } else { wall }, Flat);
            if self.turn == 0 || self.turn == 3 {
                let dir = if self.turn == 0 { -1 } else { 1 };
                let cx = self.x - dir * 3;
                let cy = self.y + 13;
                for k in [4, 14, 24] {
                    let x = cx + dir * k;
                    let y = cy - k / 2;
                    self.p.rect(x - 2, y - 7, 5, 8, 0x4a3834);
                    self.p.rect(
                        x - 1,
                        y - 6,
                        3,
                        6,
                        if style == 0 { 0x284942 } else { 0x995248 },
                    );
                    for i in [-1, 1] {
                        self.p.line(x + 2 * i, y - 2, x + 3 * i, y + 3, INK);
                    }
                    self.p.line(x - 2, y + 1, x + 2, y - 1, 0xe5d8c2);
                }
            }
        } else if style < 5 {
            let h = if n == 1 { 15 } else { 28 };
            self.slab(13, h, false);
            if n == 2 {
                self.at(2, -1, h).slab(9, 12, false);
            }
            self.at(-4, 1, h + if n == 2 { 12 } else { 0 }).vent();
        } else if style < 8 {
            let h = if n == 1 { 13 } else { 23 };
            self.house(
                15,
                12,
                h,
                if style == 7 { Brick } else { Cream },
                if style == 5 { Slate } else { Tile },
            );
            for d in [-1, 1] {
                let (a, b) = self.point(d * 9, 1, h + 11);
                self.p.rect(a - 1, b - 5, 3, 7, 0x714c42);
                self.p.rect(a - 2, b - 6, 5, 1, INK);
            }
        } else {
            let h = if n == 1 { 12 } else { 21 };
            let mat = if style == 10 { Timber } else { wall };
            let roof = if style == 9 { Tile } else { Slate };
            // Offset bay and garden, with painted low perimeter fencing.
            let mut parts = [(0, -3, 12, 9, h, mat, roof), (4, 9, 6, 4, h - 3, mat, roof)];
            parts.sort_unstable_by_key(|&(a, b, ..)| self.point(a, b, 0).1);
            for (u, v, w, d, f, m, r) in parts {
                self.at(u, v, 0).house(w, d, f, m, r);
            }
            for d in [-1, 1] {
                self.p
                    .line(self.x, self.y + 14, self.x + d * 28, self.y, 0x66594b);
                self.p
                    .line(self.x, self.y + 11, self.x + d * 28, self.y - 3, 0xc0ae8d);
                for k in (0..29).step_by(7) {
                    self.p
                        .rect(self.x + d * k, self.y + 10 - k / 2, 1, 5, 0x756447);
                }
            }
            self.at(-11, 11, 0).shrub(4);
        }
    }

    pub(super) fn vent(&mut self) {
        let (x, y) = (self.x, self.y);
        self.p.rect(x - 4, y - 4, 9, 6, 0x626569);
        self.p.rect(x - 4, y - 5, 9, 2, 0xbabbb6);
        for j in [-3, -1, 1, 3] {
            self.p.rect(x + j, y - 3, 1, 4, 0x8d9599);
        }
    }

    pub(super) fn commercial(&mut self, n: i32, v: u32) {
        let style = v % 10;
        self.diamond(15, if self.snow { SNOW } else { 0xadab9b });
        if n == 1 {
            self.house(
                14,
                13,
                14,
                if style < 5 { Brick } else { Cream },
                if style < 4 { Tile } else { Flat },
            );
            self.awning(14, 13);
            if style >= 7 {
                self.at(1, -1, 14).sign(v / 13 % 5);
            }
            return;
        }
        if n >= 3 || style < 3 {
            let h = if n == 2 {
                29 + (v % 4) as i32 * 4
            } else {
                44 + ((v >> 5) % 7) as i32 * 8
            };
            if style == 2 || style == 6 {
                self.house(14, 14, h, if style == 2 { Brick } else { Stone }, Flat);
                for d in [-1, 1] {
                    for k in [2, 8, 14, 20, 26] {
                        let x = self.x + d * k;
                        let b = self.y + 14 - k / 2;
                        self.p.line(
                            x,
                            b - 1,
                            x,
                            b - h + 2,
                            if d < 0 { 0xf1d6ac } else { 0x976e56 },
                        );
                    }
                }
                self.at(0, 0, h).vent();
            } else {
                self.slab(14, h, false);
                let top = if style == 1 || style == 3 || style == 8 {
                    0
                } else {
                    11 + (v % 3) as i32 * 4
                };
                if top > 0 {
                    self.at(-2, 1, h).slab(10, top, false);
                }
                self.at(-4, -1, h + top).vent();
                if n >= 3 {
                    self.at(3, 2, h + top).mast(9);
                }
            }
            return;
        }
        // Shops in the intermediate tier grow into galleries. A deep display
        // window and an inset penthouse read clearly even below 1x zoom.
        let h = if style < 6 { 18 } else { 27 };
        let color = if style < 6 {
            0x514963
        } else if style < 8 {
            0x29616b
        } else {
            0x634f41
        };
        self.house(14, 14, h, if style < 6 { Blue } else { Cream }, Flat);
        for sign in [-1, 1] {
            for j in 1..28 {
                let x = self.x + sign * j;
                let y = self.y + 14 - j / 2;
                let c = if j % 6 == 1 {
                    IVORY
                } else if self.night {
                    if j % 9 == 1 { LIGHT } else { 0x6d8499 }
                } else if sign < 0 {
                    0xb4e1ef
                } else {
                    0x75acc0
                };
                self.p.line(x, y - h + 2, x, y - h + 8, c);
                self.p.pixel(x, y - h + 9, IVORY);
                if style == 4 || style == 8 {
                    self.p.line(
                        x,
                        y - 5,
                        x,
                        y - 4,
                        if self.night { 0xffd693 } else { 0xdb8e7b },
                    );
                }
            }
        }
        let mut roof = self.at(0, 0, h);
        roof.diamond(13, if roof.snow { SNOW } else { color });
        roof.at(-4, 1, 0).vent();
        roof.at(6, -3, 0).mast(4);
    }

    pub(super) fn workshop(&mut self, n: i32, v: u32) {
        let style = v % 9;
        let h = if n == 1 {
            9 + (v % 4) as i32
        } else {
            15 + 3 * n
        };
        self.diamond(15, if self.snow { SNOW } else { 0x989587 });
        let finish = match style {
            0 | 1 => Brick,
            2 | 3 => Ochre,
            4 | 5 => Stone,
            _ => Steel,
        };
        self.house(14, 13, h, finish, Flat);
        let (x, y) = (self.x, self.y - h);
        let color = if self.snow {
            SNOW
        } else {
            match style {
                0 => 0x774238,
                1 => 0x804b3c,
                2 | 3 => 0xc9c2aa,
                4 => 0xc6c3b7,
                _ => 0x65717b,
            }
        };
        self.at(0, 0, h).diamond(13, color);
        // Two or three north-light sheds; continuous clerestory glazing,
        // broad shallow roofs and a striped loading dock at street level.
        let teeth = if style < 3 { 2 } else { 3 };
        for j in 0..teeth {
            let a = -13 + 26 * j / teeth;
            let b = -13 + 26 * (j + 1) / teeth;
            let l = self.point(a, 13, h + 6);
            let r = self.point(a, -13, h + 6);
            let u = self.point(b, -13, h);
            let f = self.point(b, 13, h);
            let low = (l.0, l.1 + 6);
            let far = (r.0, r.1 + 6);
            self.p.poly(&[l, r, far, low], 0x6c8597);
            self.p.poly(&[low, l, f], 0x867765);
            self.p.poly(&[l, r, u, f], color);
            self.p.line(l.0, l.1, r.0, r.1, 0xb5b9b4);
            self.p.line(l.0, l.1, f.0, f.1, 0x555656);
            self.p.line(r.0, r.1, u.0, u.1, 0x58616b);
        }
        for d in [-1, 1] {
            for k in 1..27 {
                let u = x + d * k;
                let b = y + h + 13 - k / 2;
                if n == 1 {
                    self.p
                        .line(u, b - 8, u, b - 2, if d < 0 { 0xc7b899 } else { 0x8c7d6a });
                    self.p
                        .pixel(u, b - 1, if k % 4 < 2 { 0xd7a854 } else { 0x443e32 });
                } else if k > 6 && k < 19 {
                    self.p.line(u, b - 8, u, b - 1, 0x555b5d);
                    for m in [2, 4, 6] {
                        self.p.pixel(u, b - m, 0x7f898b);
                    }
                }
            }
        }
        if style == 0 || style == 5 || style == 7 || n > 2 {
            self.at(5, -8, h + 3)
                .stack(19 + (v % 3) as i32 * 4, n >= 2 && style == 0);
        } else if n > 1 {
            self.at(-5, -6, h + 3).vent();
        }
    }
}
