//! Infrastructure is drawn on the real tile graph, including overlays that
//! share a road or bridge. Moving sprites take their paths from the city.
use super::light::Sky;
use super::*;

const STEPS: [(i32, i32); 4] = [(16, 8), (-16, 8), (-16, -8), (16, -8)];
pub(super) fn path(k: Kind) -> bool {
    matches!(
        id(k),
        "footpath502"
            | "bikeLane502"
            | "bikePath502"
            | "crossing502"
            | "footbridge502"
            | "underpass502"
            | "walkTransfer502"
            | "stationCyclePath008"
            | "stationWalkTransfer008"
    )
}
fn ribbon(p: &mut Canvas, x: i32, y: i32, edges: [bool; 4], w: i32, c: u32) {
    diamond(p, x, y, w * 2, c, 255);
    for ((dx, dy), on) in STEPS.into_iter().zip(edges) {
        if !on {
            continue;
        }
        let h = w / 2 * (dx * dy).signum();
        p.poly(
            &[
                (x - w, y + h),
                (x + w, y - h),
                (x + w + dx, y - h + dy),
                (x - w + dx, y + h + dy),
            ],
            c,
        );
    }
}
fn rail(p: &mut Canvas, x: i32, y: i32, edges: [bool; 4], tram: bool) {
    if !tram {
        ribbon(p, x, y, edges, 11, 0x72604b);
    }
    for ((dx, dy), on) in STEPS.into_iter().zip(edges) {
        if !on {
            continue;
        }
        let dir = (dx * dy).signum();
        if !tram {
            for j in 0..4 {
                let (u, v) = (x + dx * j / 4, y + dy * j / 4);
                p.line(u - 6, v + 3 * dir, u + 6, v - 3 * dir, 0x594937);
            }
        }
        for a in [-1, 1] {
            let reach = if tram { 3 } else { 4 };
            let (u, v) = (x + a * reach, y - a * dir * 2);
            // A bright rail head with a shaded side stays visible when
            // a distant stretch is sampled between two screen pixels.
            p.line(u, v + 1, u + dx, v + dy + 1, 0x393837);
            if !tram {
                p.line(u, v - 1, u + dx, v + dy - 1, 0xc3bbb3);
            }
            p.line(u, v, u + dx, v + dy, if tram { 0xc5c7c3 } else { 0xefede4 });
        }
    }
}
fn signal(p: &mut Canvas, x: i32, y: i32, t: u32) {
    // Dark visors leave the active lens readable in daylight.
    p.rect(x - 2, y - 1, 5, 2, 0x373b3c);
    p.rect(x - 1, y - 13, 2, 13, 0x282d2c);
    p.rect(x - 1, y - 8, 1, 6, 0x657072);
    p.rect(x - 3, y - 19, 7, 13, 0x141b1a);
    p.rect(x - 2, y - 20, 5, 1, 0x374041);
    p.rect(x + 3, y - 18, 1, 11, 0x2a3334);
    let active = if t < 18 {
        2
    } else if t < 22 {
        1
    } else {
        0
    };
    for (row, (bright, dim)) in [
        (0xe83f31, 0x502824),
        (0xf3c631, 0x433722),
        (0x50d977, 0x1b432f),
    ]
    .into_iter()
    .enumerate()
    {
        let v = y - 18 + row as i32 * 4;
        p.rect(x - 2, v - 1, 5, 1, 0x0e1515);
        p.rect(x - 2, v, 5, 3, if row == active { bright } else { dim });
        if row == active {
            p.rect(x - 1, v, 2, 1, 0xf1eabd);
        }
    }
}

fn lantern(p: &mut Canvas, x: i32, y: i32, night: bool) {
    p.rect(x - 1, y - 1, 5, 2, 0x545b5e);
    p.rect(x, y - 20, 2, 20, 0x333b41);
    p.rect(x, y - 17, 1, 14, 0x828889);
    p.rect(x - 1, y - 4, 3, 4, 0x43484b);
    p.line(x + 1, y - 15, x + 5, y - 19, 0x444c50);
    p.rect(x, y - 20, 9, 2, 0x42494a);
    p.rect(x + 3, y - 19, 6, 4, 0x374041);
    p.rect(x + 4, y - 18, 4, 2, if night { 0xffdc83 } else { 0xe4dbad });
    p.pixel(x + 4, y - 18, 0xfff4da);
}

fn cabinet(p: &mut Canvas, x: i32, y: i32, seed: u32) {
    let face = if seed & 1 == 0 { 0x7c898c } else { 0x68877d };
    p.rect(x - 3, y - 1, 9, 2, 0x464e50);
    p.rect(x - 3, y - 8, 7, 8, 0x4b5759);
    p.rect(x - 3, y - 7, 5, 7, face);
    p.rect(x - 3, y - 8, 6, 1, 0xb4bdbc);
    p.rect(x - 2, y - 6, 3, 1, 0x445960);
    p.rect(x - 2, y - 4, 2, 1, 0xd3cea6);
    p.pixel(x + 1, y - 2, 0x374746);
}

// The projected curb lies to either side of a half-tile road segment.
// Draw joints only where the sidewalk does not cut across a turning lane.
fn paving(p: &mut Canvas, pos: (i32, i32), d: (i32, i32), width: i32, junction: bool) {
    let (x, y) = pos;
    let (dx, dy) = d;
    let dir = (dx * dy).signum();
    let first = if junction { (width + 3) / 2 } else { 0 };
    for side in [-1, 1] {
        let edge = side * (width + 1);
        let (a, b) = (x + edge, y - edge * dir / 2);
        let shade = if side * dir > 0 { 0x777e7f } else { 0x8c908b };
        p.line(
            a + dx * first / 8,
            b + dy * first / 8,
            a + dx,
            b + dy,
            shade,
        );
        for j in (first..8).step_by(2) {
            let (u, v) = (a + dx * j / 8, b + dy * j / 8);
            p.line(u, v, u + 2 * side, v - side * dir, 0x6b7270);
            p.rect(u + 2 * side, v - side * dir - 1, 2, 1, 0xa8aca4);
        }
    }
}

fn crossing(p: &mut Canvas, x: i32, y: i32, dx: i32, dy: i32, w: i32) {
    let sign = (dx * dy).signum();
    let half = (w - 1) / 2;
    let (a, b) = (x + dx, y + dy);
    // A fine stop line and short, broken white bars across each approach.
    p.line(
        a - half * 2,
        b + half * sign,
        a + half * 2,
        b - half * sign,
        0xbcc3c7,
    );
    for j in (-half..=half).step_by(2) {
        let (u, v) = (a + j * 2, b - j * sign);
        p.line(u - dx / 8, v - dy / 8, u - dx / 4, v - dy / 4, 0xe0e2dc);
    }
}
fn path_tile(p: &mut Canvas, x: i32, y: i32, k: Kind, edges: [bool; 4]) {
    let code = id(k);
    let raised = code == "footbridge502";
    let submerged = code == "underpass502";
    let bike = code.contains("bike") || code.contains("Cycle");
    let floor = if raised { y - 10 } else { y };
    if raised {
        for dx in [-10, 10] {
            p.rect(x + dx, y - 12, 3, 14, 0x676e78);
        }
    }
    ribbon(p, x, floor, edges, 8, 0x655d56);
    ribbon(
        p,
        x,
        floor,
        edges,
        6,
        if bike {
            0x527e70
        } else if submerged {
            0x575958
        } else {
            0xbcab8d
        },
    );
    if code == "crossing502" {
        for k in -3..=3 {
            p.line(x + 2 * k - 5, y + k + 3, x + 2 * k + 5, y + k - 3, 0xf5edc8);
        }
    } else if bike {
        for u in [-3, 3] {
            p.ellipse(x + u, y, 2, 2, 0xeae9cc);
            p.pixel(x + u, y, 0x397569);
        }
        p.line(x - 3, y + 1, x + 1, y - 3, 0xf9efd2);
    } else if raised || submerged {
        for k in 0..5 {
            p.line(
                x - 5 + k * 2,
                floor + 3 + k,
                x + 5 + k * 2,
                floor - 2 + k,
                0xe0dfd9,
            );
        }
    }
}

pub(super) fn surface(s: &Scene, t: Tile, stamp: &mut Stamp, sky: &mut Sky) {
    let z = s.view.zoom;
    let c = s.town.cells[t.i].kind;
    let (x, y) = (stamp.x, stamp.y);
    let p = &mut stamp.pixels;
    let near = s.near(t);
    let edges = near.map(|a| a.is_some_and(|i| s.town.cells[i].kind.is_road()));
    let seed = s.seed(t.i);
    let link = |codes: &[&str]| near.map(|a| a.is_some_and(|i| s.layered(i, codes)));
    let has = |name| s.layered(t.i, &[name]);
    let bridge = s.town.under(t.i).kind == Water;
    let wet = matches!(s.town.weather, 1 | 3);
    if path(c) {
        path_tile(
            p,
            x,
            y,
            c,
            near.map(|a| {
                a.is_some_and(|i| path(s.town.cells[i].kind) || s.town.cells[i].kind.is_road())
            }),
        );
    }
    if c.is_road() {
        let n = edges.into_iter().filter(|&b| b).count();
        let width = match id(c) {
            "alley" => 5,
            "coll" => 9,
            "art" => 11,
            "hwy" => 13,
            _ => 8,
        };
        if bridge {
            ribbon(p, x, y + 5, edges, width + 3, 0x464c53);
            ribbon(p, x, y + 3, edges, width + 3, 0x71787b);
        }
        ribbon(p, x, y, edges, width + 4, 0x474e49);
        ribbon(
            p,
            x,
            y,
            edges,
            width + 3,
            if sky.snow { 0xdddddb } else { 0x9fa298 },
        );
        ribbon(p, x, y, edges, width, if wet { 0x353d44 } else { 0x4c5055 });
        let junction = n >= 3;
        let straight = n == 2 && ((edges[0] && edges[2]) || (edges[1] && edges[3]));
        if z >= 0.65 {
            for j in 0..19 {
                let noise = hash(seed ^ j);
                let v = (noise % 13) as i32 - 6;
                let r = 2 * (width - v.abs()).max(1);
                let u = ((noise >> 10) % (2 * r + 1) as u32) as i32 - r;
                p.rect(
                    x + u,
                    y + v,
                    2,
                    1,
                    if j % 3 == 0 { 0x626263 } else { 0x474849 },
                );
            }
            if seed % 6 == 3 {
                p.ellipse(x + 2, y + 3, 3, 1, 0x3d4245);
                p.rect(x + 1, y + 2, 3, 1, 0x797877);
            }
        }
        for ((dx, dy), on) in STEPS.into_iter().zip(edges) {
            if !on {
                continue;
            }
            let dir = (dx * dy).signum();
            let a = if width > 8 { 0 } else { 1 };
            let (sx, sy) = (x + dx * a / 4, y + dy * a / 4);
            if width > 8 && !junction {
                p.line(sx, sy + 1, x + dx, y + dy + 1, 0xf7f0d8);
                p.line(sx, sy, x + dx, y + dy, 0xe8c957);
            } else if !junction {
                p.line(sx, sy, x + dx, y + dy, 0xd1d5d1);
            }
            if z >= 0.65 && !bridge {
                paving(p, (x, y), (dx, dy), width, n >= 2 && !straight);
            }
            if width > 8 && !junction {
                for lane in [-5, 5] {
                    let (u, v) = (x + lane, y - lane * dir / 2);
                    p.line(
                        u + dx / 2,
                        v + dy / 2,
                        u + dx * 3 / 4,
                        v + dy * 3 / 4,
                        0x91979b,
                    );
                }
            }
            if junction && id(c) != "hwy" {
                crossing(p, x, y, dx, dy, width);
            }
            if bridge {
                let lane = (width + 2) * dir;
                p.line(
                    x + lane,
                    y - width / 2 - 4,
                    x + lane + dx,
                    y - width / 2 + dy - 4,
                    0xbdbdba,
                );
            }
            if has("busLane") || has("bikeLane") {
                p.line(
                    x + 5,
                    y - 2 * dir,
                    x + dx + 5,
                    y + dy - 2 * dir,
                    if has("busLane") { 0xd76149 } else { 0x62cf9b },
                );
            }
        }
        if has("oneway") {
            p.line(x - 3, y - 3, x + 3, y, 0xffffff);
            p.line(x + 3, y, x - 1, y, 0xffffff);
        }
        if has("flyover") || has("interchange") {
            for d in [-9, 9] {
                p.rect(x + d, y - 12, 4, 12, 0x757775);
            }
            let mut ramp = link(&["flyover", "interchange"]);
            if !ramp.contains(&true) {
                ramp = edges;
            }
            ribbon(p, x, y - 12, ramp, 10, 0xc0bdaf);
            ribbon(p, x, y - 12, ramp, 8, 0x454a4e);
        }
        if has("rdec") {
            for a in [-1, 1] {
                p.rect(x + 13 * a, y - 4, 2, 6, 0x513e2c);
                p.ellipse(x + 13 * a, y - 5, 4, 4, 0x345b30);
                p.ellipse(x + 13 * a - 1, y - 7, 3, 2, 0x80a953);
            }
        }
        if has("bus") {
            p.rect(x + 13, y - 16, 2, 16, 0x354446);
            p.rect(x + 10, y - 17, 8, 8, 0x2782b7);
            p.rect(x + 11, y - 16, 6, 3, 0xf9fcf8);
            p.rect(x + 8, y - 2, 13, 3, 0x5e4136);
        }
        let bus = has("bus");
        let planted = has("rdec");
        let controlled = has("light") || (junction && id(c) != "hwy");
        let elevated = has("flyover") || has("interchange");
        if controlled {
            let phase = (s.time % 44 + seed % 44) % 44;
            signal(p, x + 6, y + 1, phase);
        }

        // L99985–91. Test the immutable world coordinates before rotation.
        let dir = if edges[0] && edges[2] { 1 } else { -1 };
        let pattern = |salt| landscape::spatial(t.i % s.town.n, t.i / s.town.n, salt);
        let pole =
            !bus && !bridge && !planted && id(c) != "hwy" && z >= 0.5 && pattern(1650) < 0.16;
        let offset = if junction {
            14
        } else if seed & 8 == 0 {
            width + 2
        } else {
            -width - 2
        };
        let base = if junction { 3 } else { offset * dir / 2 };
        if pole {
            // N/S use screen x, E/W screen y. The lantern head has its
            // own anchor on the arm; the halo stays centred at every zoom.
            let side = if pattern(1653) < 0.5 { 1 } else { -1 };
            let (u, v) = if edges[1] && edges[3] {
                (11 * side, 0)
            } else if edges[0] && edges[2] {
                (0, 5 * side)
            } else {
                (8 * side, 4 * side)
            };
            lantern(p, x + u - 2, y + v - 2, sky.night);
            sky.street_light(
                t.x + scaled(u + 4, z),
                t.y + scaled(v - 19, z),
                scaled(24, z),
                pattern(1651) < 0.5,
            );
        }
        if z >= 0.65 && !bridge && !elevated {
            if junction && !planted {
                cabinet(p, x - 21, y + 1, seed);
            } else if straight && !planted {
                // Allocate at most one piece of furniture per side.
                if !pole && seed % 11 == 4 {
                    let (u, v) = (x - offset, y + base);
                    p.rect(u, v - 13, 2, 13, 0x494f50);
                    p.rect(u - 4, v - 15, 10, 5, 0x37403f);
                    p.rect(u - 3, v - 14, 8, 3, 0x447454);
                    p.rect(u - 2, v - 13, 4, 1, 0xc8ceb8);
                } else if !pole && seed % 7 == 2 {
                    cabinet(p, x - offset, y + base, seed);
                }
                if !bus && !controlled && width < 13 {
                    let (u, v) = (x + offset, y - base);
                    match (seed >> 8) % 9 {
                        0 => cabinet(p, u, v, seed),
                        1 | 2 => {
                            p.rect(u - 1, v - 1, 4, 2, 0x545651);
                            p.rect(u, v - 6, 2, 6, 0xbf5543);
                            p.rect(u, v - 5, 2, 2, 0xf0e0bb);
                            p.rect(u, v - 6, 2, 1, 0xdd7656);
                        }
                        _ => {}
                    }
                }
            }
        }
        // Ambient traffic traverses a straight segment in either direction.
        if s.stats.pop > 0 && seed % 5 < 2 {
            let phase = (s.time % 63 + seed % 63) % 63;
            if phase < 17 {
                for j in 0..2 {
                    if !edges[j] || !edges[j + 2] {
                        continue;
                    }
                    let (dx, dy) = STEPS[j];
                    let (u, v) = (
                        x + dx * (phase as i32 - 8) / 8,
                        y + dy * (phase as i32 - 8) / 8,
                    );
                    car(p, u, v, 1., seed, sky.night);
                    break;
                }
            }
        }
    }
    for &l in s.town.layers(t.i) {
        let code = catalog::get(l).id;
        match code {
            "rail" | "tram" => {
                let mut rails = link(&["rail", "tram"]);
                if !rails.contains(&true) {
                    rails = [true, false, true, false];
                }
                if bridge {
                    ribbon(p, x, y + 3, rails, 10, 0x5a6464);
                }
                rail(p, x, y, rails, code == "tram");
                if seed % 4 == 2 {
                    p.rect(x - 10, y - 14, 2, 12, 0x56483b);
                    p.rect(x - 11, y - 15, 5, 4, 0x782c24);
                    p.rect(x - 10, y - 14, 3, 2, 0xf1e0b1);
                }
            }
            "lvline" | "hvline" => {
                let high = code == "hvline";
                let h = if high { 32 } else { 19 };
                for a in [-1, 1] {
                    let d = if high { 4 * a } else { a };
                    p.line(x + d, y, x, y - h, 0x383c40);
                    p.line(x + d + 1, y, x + 1, y - h, 0x8f8a7b);
                    p.rect(x - 7, y - h + 4, 15, 2, 0x464849);
                    for ((dx, dy), on) in STEPS.into_iter().zip(link(&["lvline", "hvline"])) {
                        if on {
                            p.line(
                                x + 5 * a,
                                y - h + 3,
                                x + 5 * a + dx,
                                y - h + 5 + dy,
                                0x343d40,
                            );
                        }
                    }
                }
            }
            "udline" | "ugcable" | "waterMain" | "wpipe" | "sewerMain" => {
                let power = matches!(code, "udline" | "ugcable");
                let color = match code {
                    "sewerMain" => 0xa57b55,
                    "udline" | "ugcable" => 0xf4ba40,
                    _ => 0x4db8d4,
                };
                if (power && s.layer == 1)
                    || (!power && matches!(s.layer, 2 | 11))
                    || s.tool.is_some_and(|k| id(k) == code)
                {
                    let links = if power {
                        link(&["udline", "ugcable"])
                    } else {
                        link(&["waterMain", "wpipe", "sewerMain"])
                    };
                    ribbon(p, x, y, links, 4, 0x3e4c56);
                    ribbon(p, x, y, links, 2, color);
                }
                p.ellipse(x - 4, y, 3, 2, 0x45515b);
                p.rect(x - 5, y - 1, 3, 1, color);
            }
            "levee" | "dock" => {
                let dock = code == "dock";
                let connections = near.map(|a| a.is_some_and(|i| s.town.cells[i].kind != Water));
                ribbon(p, x, y + 3, connections, 8, 0x4a3b2f);
                ribbon(
                    p,
                    x,
                    y,
                    connections,
                    8,
                    if dock { 0xae7e51 } else { 0x979694 },
                );
                for dx in [-8, 8] {
                    p.rect(x + dx, y - 6, 3, 8, 0x463b34);
                    p.rect(x + dx, y - 6, 3, 2, 0xe4d7ab);
                }
            }
            _ => {}
        }
    }
}

fn car(p: &mut Canvas, x: i32, y: i32, z: f32, seed: u32, night: bool) {
    let body = [0xe3cb63, 0xb94939, 0xb8c7c6, 0x426a87, 0x818177][(seed % 5) as usize];
    let mut r = |u, v, w, h, c| {
        p.rect(
            x + scaled(u, z),
            y + scaled(v, z),
            scaled(w, z).max(1),
            scaled(h, z).max(1),
            c,
        )
    };
    r(-4, -2, 9, 4, 0x22272e);
    r(-4, -3, 9, 3, body);
    r(-2, -5, 5, 2, 0x324755);
    r(-2, -5, 4, 1, body);
    r(3, -2, 2, 1, if night { 0xffdc83 } else { 0xf8edd5 });
}

pub(super) struct Traveler {
    pub(super) depth: i32,
    x: i32,
    y: i32,
    seed: u32,
    mode: u8,
    step: i32,
}
pub(super) fn moving(s: &Scene, p: &Canvas) -> Vec<Traveler> {
    let Some(life) = s.life else { return vec![] };
    let z = s.view.zoom;
    let mut result = Vec::new();
    let mut add = |path: &[usize], seed: u32, mode: u8, offset: u32| {
        if path.len() < 2 {
            return;
        }
        let frames = match mode {
            0 => 16,
            1 => 8,
            _ => 6,
        };
        let span = (path.len() - 1) as u32 * frames;
        let tick = s.time.wrapping_add(seed % 225).wrapping_add(offset) % (span * 2);
        let pos = tick.min(span * 2 - tick);
        let i = ((pos / frames) as usize).min(path.len() - 2);
        let ratio = (pos - i as u32 * frames) as f32 / frames as f32;
        let point = |index| {
            let (u, v) = s.view.coords(index);
            s.view.at(u, v, p.w, p.h)
        };
        let (a, b) = point(path[i]);
        let (u, v) = point(path[i + 1]);
        let x = a + scaled(u - a, ratio);
        let y = b + scaled(v - b, ratio);
        if x < -80 || x > p.w + 80 || y < -80 || y > p.h + 80 {
            return;
        }
        result.push(Traveler {
            depth: y + scaled(4, z),
            x,
            y,
            seed,
            mode,
            step: ((tick / 3) % 2) as i32,
        });
    };
    for (k, (mode, path, _)) in life.map_routes().enumerate() {
        if mode == 3 && s.layer != 7 {
            continue;
        }
        let seed = hash(k as u32 + 527);
        let cars = match mode {
            0 => 1,
            1 => 2,
            2 => 4,
            _ => 3,
        };
        for j in 0..cars {
            add(path, seed, mode + 2, j * 3);
        }
    }
    for (id, from, to, progress) in life.travellers() {
        let point = |i| {
            let (u, v) = s.view.coords(i);
            s.view.at(u, v, p.w, p.h)
        };
        let (x0, y0) = point(from);
        let (x1, y1) = point(to);
        let x = x0 + scaled(x1 - x0, progress);
        let y = y0 + scaled(y1 - y0, progress);
        if (-80..p.w + 80).contains(&x) && (-80..p.h + 80).contains(&y) {
            result.push(Traveler {
                depth: y + scaled(4, z),
                x,
                y,
                seed: hash(id),
                mode: 0,
                step: ((s.time.wrapping_add(id) / 3) % 2) as i32,
            });
        }
    }
    result.sort_by_key(|m| std::cmp::Reverse(m.depth));
    result
}
impl Traveler {
    pub(super) fn paint(&self, p: &mut Canvas, sky: &mut Sky, z: f32) {
        let (x, y) = (self.x, self.y);
        if self.mode == 1 {
            car(p, x, y, z, self.seed, sky.night);
            return;
        }
        let mut r = |u, v, w, h, c| {
            p.rect(
                x + scaled(u, z),
                y + scaled(v, z),
                scaled(w, z).max(1),
                scaled(h, z).max(1),
                c,
            )
        };
        if self.mode == 0 {
            let coat = [0xe3c05c, 0xd86950, 0x638ac2, 0x519477][self.seed as usize % 4];
            r(-2, -3, 4, 4, 0x282d35);
            r(-1, -5, 3, 4, coat);
            r(-1, -8, 3, 3, 0xe6b487);
            r(-1, -9, 3, 2, 0x51302b);
            r(-1 + self.step * 2, 0, 2, 1, 0x1f2230);
        } else {
            let color = match self.mode {
                2 => 0xb3342c,
                3 => 0x368460,
                4 => 0x407886,
                _ => 0xa46cbb,
            };
            r(-8, -7, 17, 9, 0x202b35);
            r(-8, -8, 17, 8, color);
            r(-8, -9, 16, 2, 0xafb1a9);
            for j in 0..4 {
                r(
                    -7 + 4 * j,
                    -6,
                    3,
                    3,
                    if sky.night { 0xffdc83 } else { 0x87b7ca },
                );
            }
            r(7, -2, 2, 2, 0xffdc83);
            sky.lamp(x + scaled(8, z), y, scaled(6, z));
        }
    }
}
