//! Industrial yards, utilities and freight handling.
use super::*;

impl Plot<'_> {
    pub(super) fn mast(&mut self, h: i32) {
        let (x, y) = (self.x, self.y);
        self.p.rect(x - 1, y - h, 2, h, INK);
        self.p.line(x, y - h, x, y, 0xa1acb5);
        self.p.rect(
            x - 1,
            y - h - 2,
            3,
            3,
            if self.night && self.t % 15 < 9 {
                LIGHT
            } else {
                0xd55747
            },
        );
    }

    pub(super) fn stack(&mut self, h: i32, smoke: bool) {
        let (x, y) = (self.x, self.y - h);
        let p = &mut self.p;
        p.rect(x - 3, y, 6, h, INK);
        for j in 1..h - 1 {
            let stripe = j < 8 && j % 5 < 2;
            p.rect(x - 2, y + j, 4, 1, if stripe { 0xd95737 } else { 0x4d555e });
            p.pixel(x - 2, y + j, if stripe { IVORY } else { 0x929a9c });
        }
        p.rect(x - 4, y - 1, 8, 2, INK);
        if smoke {
            for i in 0..4 {
                let k = ((self.t.wrapping_add(self.seed) % 32 + i * 8) % 32) as i32;
                let a = x + k * k / 46;
                let b = y - 4 - k / 2;
                let c = [0xd9d8cd, 0xc9c9c4, 0xb5b7b4, 0xa8b1b2][k as usize / 8];
                p.ellipse(a, b, 2 + k / 11, 2 + k / 18, c);
                p.ellipse(a - 1, b - 1, 1 + k / 15, 1, mix(c, IVORY, 75));
            }
        }
    }

    fn tank(&mut self, r: i32, h: i32, color: u32) {
        let (x, y) = (self.x, self.y);
        let p = &mut self.p;
        p.ellipse(x, y, r, r / 2, INK);
        let dark = mix(color, INK, 124);
        for dx in -r..=r {
            let v = y + r / 2 - (dx * dx) / (2 * r);
            let c = if dx < -r / 2 {
                color
            } else if dx < 0 {
                mix(color, IVORY, 75)
            } else {
                dark
            };
            p.line(x + dx, v - h, x + dx, v - 1, c);
            p.pixel(x + dx, v - h / 2, IVORY);
        }
        p.ellipse(x, y - h, r, r / 2, INK);
        p.ellipse(
            x,
            y - h,
            r - 1,
            r / 2 - 1,
            if self.snow { SNOW } else { 0xbec7c5 },
        );
    }

    pub(super) fn water_tower(&mut self) {
        let (x, y) = (self.x, self.y);
        for d in [-1, 1] {
            self.p.line(x + d * 9, y, x, y - 14, INK);
            self.p.line(x + d * 9, y - 15, x, y + 4, INK);
            self.p.rect(x + d * 9 - 1, y - 19, 3, 20, 0x43627b);
            self.p.line(x + d * 9 - 1, y - 19, x + d * 9 - 1, y, IVORY);
            self.p.rect(x + d * 9 - 2, y, 5, 2, INK);
        }
        self.p.rect(x - 1, y - 19, 3, 24, 0x44697e);
        self.at(0, 0, 20).tank(12, 15, 0x489bac);
        self.p.poly(
            &[(x - 12, y - 35), (x, y - 44), (x + 12, y - 35), (x, y - 30)],
            if self.snow { SNOW } else { 0xa74d3e },
        );
        self.p.poly(
            &[(x - 12, y - 35), (x, y - 44), (x - 2, y - 31)],
            if self.snow { 0xcbdbe2 } else { 0xe48750 },
        );
        self.p.rect(x - 1, y - 45, 3, 3, self.light());
    }

    fn crane(&mut self, h: i32, color: u32) {
        let (x, y) = (self.x, self.y);
        let z = y - h;
        let d = if self.turn & 1 == 0 { 1 } else { -1 };
        let p = &mut self.p;
        for k in [-1, 1] {
            let a = x + k * 7;
            p.rect(a - 3, y - 2, 7, 4, INK);
            p.rect(a - 2, z, 5, h, INK);
            p.rect(a - 1, z, 3, h - 1, color);
            p.line(a - 1, z, a - 1, y - 3, mix(color, IVORY, 95));
            p.line(a, z, x, z - 11, INK);
            p.line(a, z, x - k * 7, y - 6, color);
        }
        p.line(x, z - 11, x + d * 27, z, INK);
        p.rect(x - 1, z - 12, 3, 13, color);
        let left = x + if d < 0 { -28 } else { -13 };
        p.rect(left, z - 2, 42, 6, INK);
        p.rect(left, z - 1, 42, 3, color);
        p.rect(left, z - 1, 42, 1, IVORY);
        p.rect(x - 4, z - 6, 9, 8, IVORY);
        p.rect(x - 3, z - 5, 7, 3, 0x436175);
        let a = x + d * 22;
        let b = z + 10 + (self.t % 24).abs_diff(12) as i32 / 2;
        p.line(a, z + 2, a, b, INK);
        p.rect(a - 2, b, 5, 2, 0xffb84a);
    }

    pub(super) fn site(&mut self, n: i32) {
        let r = 12 * n;
        self.diamond(r + 2, 0xbca27c);
        for k in [0, 9, 18] {
            let (x, y) = (self.x, self.y - k);
            for d in [-1, 1] {
                self.p.line(x, y + r, x + d * 2 * r, y, INK);
                self.p.line(x, y + r - 1, x + d * 2 * r, y - 1, 0xf5c161);
                for i in (0..2 * r - 7).step_by(8) {
                    let (a, b) = (x + i * d, y + r - i / 2);
                    self.p.line(a, b, a, b - 9, INK);
                    self.p.line(a, b - 1, a + 8 * d, b - 13, 0xa55b32);
                }
            }
        }
        self.crane(38, 0xe1a233);
    }

    fn container(&mut self, c: u32) {
        let (x, y) = (self.x, self.y);
        let (a, b) = if self.turn & 1 == 0 { (9, 4) } else { (4, 9) };
        let f = x + a - b;
        self.p.poly(
            &[
                (x - 13, y - 10 + b),
                (x + b - a, y - 13),
                (x + 13, y - 10 + a),
                (f, y),
            ],
            mix(c, IVORY, 64),
        );
        for (s, w, tint) in [(-1, 2 * a, c), (1, 2 * b, mix(c, INK, 92))] {
            for k in 0..w {
                let u = f + k * s;
                let v = y + 6 - k / 2;
                self.p.line(
                    u,
                    v,
                    u,
                    v - 6,
                    if k % 3 == 0 { mix(tint, INK, 65) } else { tint },
                );
                self.p.pixel(u, v, INK);
            }
        }
    }

    fn gantry(&mut self, height: i32) {
        let (x, y) = (self.x, self.y);
        let z = y - height;
        let d = if self.turn & 1 == 0 { 1 } else { -1 };
        let p = &mut self.p;
        for sign in [-1, 1] {
            let a = x + 9 * sign;
            let b = y + 5 * sign;
            p.rect(a - 3, b - 3, 7, 5, INK);
            p.rect(a - 2, b - 3, 5, 2, 0x977254);
            for dx in -2..=2 {
                p.line(
                    a + dx,
                    b - 4,
                    x + sign * 5 + dx,
                    z + 3,
                    match dx {
                        -2 | 2 => INK,
                        -1 => 0xe56646,
                        _ => 0x9e372b,
                    },
                );
            }
            p.line(a, b - 14, x - sign * 5, z + 8, 0xa3392e);
            p.line(a, b - 18, x - sign * 5, z + 7, 0xe6644c);
            p.line(x + 5 * sign, z - 20, x + sign * 5, z + 7, INK);
            p.line(x + 6 * sign, z - 20, x + sign * 6, z + 7, 0xcc3e30);
        }
        for j in [-7, 6] {
            p.line(x + j, z - 20, x + 34 * d, z - 15, INK);
            p.line(x + j, z - 20, x - 25 * d, z + 14, INK);
        }
        for i in -24..35 {
            let a = x + d * i;
            let b = z - i / 2;
            p.line(a, b - 3, a, b + 2, INK);
            p.line(
                a,
                b - 2,
                a,
                b + 1,
                if i % 9 == 0 { IVORY } else { 0xad392e },
            );
            p.pixel(a, b - 2, 0xe57049);
        }
        p.rect(x - 7, z - 21, 15, 4, 0xca3e2f);
        p.rect(x - 4, z - 24, 8, 4, IVORY);
        let (a, b) = (x - 15 * d, z + 4);
        p.rect(a - 6, b - 8, 13, 12, INK);
        p.rect(a - 5, b - 7, 11, 10, 0xdfded3);
        p.rect(
            a - 3,
            b - 4,
            7,
            4,
            if self.night { LIGHT } else { 0x486676 },
        );
        let hook = x + 26 * d;
        let reach = z + 3 + (self.t % 40).abs_diff(20) as i32 / 3;
        p.line(hook, z - 12, hook, reach, INK);
        p.line(hook + 3, z - 13, hook + 3, reach, INK);
        p.rect(hook - 2, reach, 8, 2, 0xd9972f);
    }

    fn ship(&mut self, n: i32) {
        let len = n * 10;
        let mut points = [
            self.point(-len, -9, 0),
            self.point(len - 6, -9, 0),
            self.point(len, 0, 0),
            self.point(len - 6, 9, 0),
            self.point(-len, 9, 0),
        ];
        for j in 0..10 {
            self.p.poly(
                &points,
                if j < 3 {
                    0x914032
                } else if j == 9 {
                    0xbbad93
                } else {
                    0x435969
                },
            );
            for pt in &mut points {
                pt.1 -= 1;
            }
        }
        self.at(-len + 10, 0, 10).house(7, 7, 13, White, Flat);
        self.at(-len + 10, 0, 23).mast(11);
        self.at(-len + 20, 0, 10).stack(17, false);
        self.at(len - 14, 0, 10).container(0xb15d3e);
    }

    pub(super) fn freight(&mut self, n: i32, id: &str) {
        let port = matches!(
            id,
            "port" | "dock" | "containerPort" | "bulkTerminal" | "shipyard"
        );
        let r = 16 * n - 2;
        self.diamond(r, 0x78797a);
        for k in [-r + 4, r - 4] {
            let (a, b) = self.point(k, -r, 0);
            let (c, d) = self.point(k, r, 0);
            self.p.line(a, b, c, d, 0xd9d5b6);
            for i in (-r + 6..r - 5).step_by(12) {
                let (x, y) = self.point(k, i, 0);
                self.p.line(x, y, x + 4, y - 2, 0xe9bc52);
            }
        }
        if id == "shipyard" {
            self.diamond(r - 9, 0x597f8c);
            self.ship(n);
            self.at(-r + 10, r - 12, 0).gantry(47);
            self.at(r - 16, 0, 0).house(11, 20, 12, Steel, Saw);
            return;
        }
        if n > 1 && !port {
            self.at(-r + 19, 0, 0).house(16, r - 11, 17, Steel, Flat);
            for j in (-r + 16..r - 14).step_by(14) {
                self.at(-r + 23, j, 17).vent();
                self.at(-r + 40, j, 0).container(0xc8ccbe);
            }
        }
        let mut stacks = Vec::new();
        for i in 0..n {
            for j in 0..2 * n {
                let a = 23 * i - (n - 1) * 11 + if port { 3 } else { 12 };
                let b = 12 * j - (2 * n - 1) * 6;
                if (!port && n > 1 && a < -r + 47) || a + 9 > r || b.abs() + 4 > r {
                    continue;
                }
                stacks.push((a, b, i, j));
            }
        }
        stacks.sort_unstable_by_key(|&(a, b, ..)| self.point(a, b, 0).1);
        for (a, b, i, j) in stacks {
            let pick = (i * 3 + j + (self.seed % 7) as i32) as usize;
            for z in 0..1 + ((pick + 1) % 3) {
                let c = [0x995037, 0x436f8d, 0x347569, 0xab693f, 0x8a979e, 0x42618a]
                    [(pick + z * 3) % 6];
                self.at(a, b, 7 * z as i32).container(c);
            }
        }
        if port {
            for j in 0..n.min(3) {
                self.at(-r + 17, (2 * j + 1 - n.min(3)) * 18, 0)
                    .gantry(38 + n * 4);
            }
        }
        if n > 1 {
            self.at(r - 10, -r / 2, 0).crane(24, 0xe4a72a);
            self.at(r - 14, r / 3, 0).crane(27, 0xdf9c21);
            self.at(r - 14, r - 15, 0).house(10, 10, 14, White, Flat);
            for j in (-r + 7..r).step_by(13) {
                self.at(j, r - 5, 0).tree(5);
            }
        }
    }

    fn concourse(&mut self, n: i32) {
        let r = n * 16 - 3;
        self.diamond(r, 0x979592);
        for j in [-17, -10, -2, 5] {
            let (a, b) = self.point(-r, j, 0);
            let (c, d) = self.point(r, j, 0);
            self.p.line(a, b, c, d, INK);
        }
        self.at(0, -r / 2, 0)
            .house(r - 10, r / 2 - 7, 21, White, Flat);
        // A barrel-vaulted departure hall. Every longitudinal rib is
        // projected independently so the tracks still align after a turn.
        let radius = (r / 3).min(25);
        let side = if self.turn & 1 == 0 { 1 } else { -1 };
        let (x, y) = self.point(0, -r / 2, 21);
        let len = r - 9;
        for j in -len..=len {
            let (a, b) = (x + side * j, y + j / 2);
            for k in -radius..=radius {
                let z = (((radius * radius - k * k) as f32).sqrt() * 0.8) as i32;
                let c = if j % 11 == 0 || k % 9 == 0 {
                    0x8da0ad
                } else if k < 0 {
                    0xd2e0e3
                } else {
                    0xaec3d1
                };
                self.p.pixel(a - k * side, b + k / 2 - z, c);
                self.p.pixel(a - k * side, b + k / 2 - z + 1, c);
            }
        }
        for track in [4, 22, 40] {
            if track >= r - 10 {
                continue;
            }
            for j in -r + 8..r - 9 {
                let (a, b) = self.point(j, track, 0);
                self.p.line(a, b - 9, a, b - 1, 0xe2e3d9);
                self.p.pixel(a, b - 3, 0x4268a3);
                if j % 5 != 0 {
                    self.p.line(
                        a,
                        b - 7,
                        a,
                        b - 5,
                        if self.night { LIGHT } else { 0x385168 },
                    );
                }
            }
        }
        self.at(-r + 14, r / 2, 0)
            .house(10, r / 2 - 5, 13, White, Flat);
        for j in (-r + 9..r - 4).step_by(13) {
            self.at(j, r - 7, 0).tree(5);
        }
    }

    pub(super) fn station(&mut self, n: i32, id: &str) {
        let r = n * 16 - 2;
        if id == "hsrStation" && n >= 2 {
            self.concourse(n);
            return;
        }
        let airport = matches!(id, "airport" | "megaport");
        self.diamond(r, 0x868c8d);
        for k in [-6, -2, 2, 6] {
            let (a, b) = self.point(-r, r - 8 + k, 0);
            let (c, d) = self.point(r, r - 8 + k, 0);
            self.p.line(a, b, c, d, if airport { IVORY } else { INK });
        }
        if id == "parking" {
            for i in -n..=n {
                let mut car = self.at(8 * i, 0, 0);
                car.container(if i % 2 == 0 { 0xd05b43 } else { 0x487ab1 });
            }
            return;
        }
        let old = matches!(id, "station" | "grandStation" | "stPancras");
        self.at(0, -6, 0).house(
            r - 2,
            (r - 8).max(5),
            15 + n * 2,
            if old { Brick } else { White },
            if old { Slate } else { Flat },
        );
        if airport {
            self.at(r - 8, -6, 18).house(4, 4, 30, White, Flat);
            self.at(r - 8, -6, 48).house(7, 7, 10, Glass, Flat);
            self.at(r - 8, -6, 58).mast(13);
        } else {
            self.at(0, -6, 15 + n * 2).house(r - 5, 5, 8, Glass, Hip);
            let (x, y) = self.point(0, r - 8, 0);
            let sign = if self.turn & 1 == 0 { 1 } else { -1 };
            for i in -r + 4..r - 3 {
                let a = x + i * sign;
                let b = y + i / 2;
                self.p.line(a, b - 9, a, b - 1, 0xe5e6de);
                self.p.pixel(a, b - 2, 0xbf4337);
                if i % 4 != 0 {
                    self.p.line(
                        a,
                        b - 7,
                        a,
                        b - 5,
                        if self.night { LIGHT } else { 0x375068 },
                    );
                }
            }
        }
    }

    pub(super) fn industrial(&mut self, n: i32, id: &str) {
        let r = 16 * n - 3;
        self.diamond(r + 1, 0x92958b);
        match id {
            "solar" | "solarFarm" => {
                for j in (-r + 5..r).step_by(10) {
                    let (x, y) = self.point(0, j, 4);
                    let sign = if self.turn & 1 == 0 { 1 } else { -1 };
                    for k in -r + 3..r - 3 {
                        let a = x + sign * k;
                        let b = y + k / 2;
                        if k % 9 == 0 {
                            self.p.rect(a, b, 1, 5, INK);
                        }
                        self.p
                            .line(a, b - 7, a, b, if k % 7 == 0 { 0x7c9daf } else { 0x2c4f76 });
                        self.p.pixel(a, b - 7, 0xb0c9dd);
                    }
                }
            }
            "wind" | "offshoreWind" | "windmill" => {
                let (x, y) = (self.x, self.y - 37);
                if id == "windmill" {
                    self.house(8, 8, 28, Brick, Hip);
                } else {
                    self.p.rect(x - 2, y, 5, 38, 0x96b0b5);
                    self.p.rect(x - 2, y, 2, 38, IVORY);
                }
                let blades = if id == "windmill" { 4 } else { 3 };
                for j in 0..blades {
                    let t = j as f32 * std::f32::consts::TAU / blades as f32 + self.t as f32 * 0.08;
                    let (a, b) = (x + (t.cos() * 21.) as i32, y + (t.sin() * 21.) as i32);
                    self.p.line(x, y, a, b, INK);
                    self.p.line(x, y - 1, a, b - 1, IVORY);
                    self.p.line(x + 1, y, a + 1, b, IVORY);
                }
                self.p.ellipse(x, y, 3, 3, 0xca5e3e);
            }
            "nuclear" | "smr" => {
                self.house(r - 1, r - 2, 12, Steel, Flat);
                for side in [-1, 1] {
                    let (x, y) = self.point(side * r / 2, 0, 12);
                    for k in 0..34 {
                        let w = 7 + (k - 23) * (k - 23) / 72;
                        self.p.rect(x - w, y - k, 2 * w, 1, 0x839199);
                        self.p.rect(x - w, y - k, w, 1, 0xd5d6ce);
                    }
                    self.p.ellipse(x, y - 34, 9, 4, 0x535e6b);
                }
            }
            "farm" | "bigFarm" | "ranch" | "cgarden" => {
                self.diamond(r, 0x996642);
                for i in (-r + 2..r).step_by(4) {
                    let (a, b) = self.point(i, -r, 0);
                    let (c, d) = self.point(i, r, 0);
                    self.p.line(
                        a,
                        b,
                        c,
                        d,
                        if self.snow {
                            SNOW
                        } else if self.season == 2 {
                            0xd8b044
                        } else {
                            0x80aa4e
                        },
                    );
                }
                self.at(-r / 2, -r / 2, 0).house(9, 8, 11, Brick, Tile);
                self.at(0, -r / 2, 0).tank(5, 18, 0xb7b7a9);
            }
            "oilwell" | "gaswell" | "mine" => {
                for d in [-1, 1] {
                    self.p
                        .line(self.x + d * 13, self.y, self.x, self.y - 39, INK);
                    for j in 1..6 {
                        self.p.line(
                            self.x + d * (13 - j * 2),
                            self.y - 6 * j,
                            self.x - d * (11 - j * 2),
                            self.y - 6 * j - 6,
                            0x654740,
                        );
                    }
                }
                self.mast(42);
            }
            "gasDepot" | "fuelDepot" | "grainSilo" | "sewage" | "waterTreatment"
            | "serviceReservoir" | "reclaimedWater" | "advancedSewage" | "desalination"
            | "brewery" => {
                for i in -n + 1..n {
                    self.at(11 * i, -11 * i, 0).tank(
                        9,
                        if id == "grainSilo" { 32 } else { 13 },
                        0x86a1ac,
                    );
                }
            }
            "distSubstation" | "switchingStation" | "substation" | "hvSubstation"
            | "gridControl" | "bess" | "microgrid" => {
                self.house(r - 2, r - 3, 10, Steel, Flat);
                for i in [-7, 7] {
                    self.at(i, 0, 10).mast(16);
                }
                self.p
                    .line(self.x - 7, self.y - 27, self.x + 7, self.y - 20, INK);
                self.p
                    .line(self.x - 7, self.y - 24, self.x + 7, self.y - 17, INK);
            }
            "hydro" | "pumpedStorage" | "levee" | "riverIntake" => {
                self.diamond(r, 0x4992ac);
                self.house(r, 5, 11, Steel, Flat);
                for k in -n..=n {
                    self.at(k * 10, 0, 11).house(3, 5, 5, Stone, Flat);
                }
            }
            "warehouse" | "coldStorage" | "distributionCenter" | "datacenter" | "kitchen"
            | "pumpStation" | "groundwater" | "boosterStation" | "sewerLift" | "valveStation"
            | "utilityPortal" => {
                self.house(r, r - 1, 12 + n, Steel, Flat);
                self.at(0, 0, 12 + n).tank(6, 6, 0x6d96a7);
            }
            _ => {
                let plant = matches!(
                    id,
                    "plant"
                        | "battersea"
                        | "ccgt"
                        | "geo"
                        | "biomass"
                        | "peaker"
                        | "wasteIncinerator"
                );
                self.house(
                    r,
                    r - 2,
                    12 + 3 * n,
                    if plant { Steel } else { Brick },
                    if plant { Flat } else { Saw },
                );
                for i in [-1, 1] {
                    self.at(i * r / 2, -5, 14 + 3 * n)
                        .stack(21 + n * 3, plant || id == "refinery");
                }
                if plant {
                    let (x, y) = (self.x, self.y - 3);
                    self.p.ellipse(x, y, 6, 6, INK);
                    for i in -1..=1 {
                        self.p.line(x + i + 1, y - 4, x + i - 2, y, LIGHT);
                        self.p.line(x - 2, y, x + 2, y, LIGHT);
                        self.p.line(x + i + 2, y, x + i - 1, y + 4, LIGHT);
                    }
                }
            }
        }
    }
}
