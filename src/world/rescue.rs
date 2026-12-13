//! T455 L99946–69. Follow the same directed street segment as the simulation.
//! Each vehicle is made from projected faces and markings in local coordinates.
use super::*;

pub(super) struct Vehicle {
    pub(super) depth: i32,
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    service: usize,
    flash: bool,
}

pub(super) fn moving(scene: &Scene, p: &Canvas) -> Vec<Vehicle> {
    let z = scene.view.zoom;
    let mut cars = Vec::new();
    for (service, from, to, progress) in scene.town.rescue_vehicles() {
        let (x0, y0) = scene.position(p, from, 1);
        let (x1, y1) = scene.position(p, to, 1);
        let x = x0 + scaled(x1 - x0, progress);
        let y = y0 + scaled(y1 - y0, progress);
        let margin = scaled(24, z);
        if x < -margin || x >= p.w + margin || y < -margin || y >= p.h + margin {
            continue;
        }
        cars.push(Vehicle {
            depth: y + scaled(1, z),
            x,
            y,
            dx: (x1 - x0).signum(),
            dy: (y1 - y0).signum(),
            service,
            flash: (scene.time / 5 + service as u32).is_multiple_of(2),
        });
    }
    cars.sort_by_key(|q| std::cmp::Reverse(q.depth));
    cars
}

impl Vehicle {
    pub(super) fn paint(&self, p: &mut Canvas, sky: &mut light::Sky, z: f32) {
        // The near side is always visible. The cab changes end on a turn.
        let at = |along: i32, across: i32, height: i32| {
            (
                self.x + scaled(self.dx * (along - self.dy * across), z),
                self.y + scaled(self.dy * along + across - 2 * height, z * 0.5),
            )
        };
        let (half, width, h, body, roof, stripe) = match self.service {
            0 => (10, 4, 8, 0xbf3028, 0xef5140, 0xffdc70),
            1 => (7, 3, 6, 0x24395c, 0xe5eef7, 0x65bdf2),
            _ => (8, 4, 8, 0xe4e5dc, 0xfffbef, 0xe14434),
        };
        let nose = half * self.dy;
        let dark = 0x172331;
        let glass = if sky.night { 0x667e90 } else { 0x314a63 };
        let lamp = if self.flash { 0xff4438 } else { 0x41c9ff };
        if z < 0.5 {
            p.ellipse(self.x, self.y - 1, 3, 2, dark);
            p.rect(self.x - 2, self.y - 3, 5, 3, roof);
            p.rect(self.x - 1, self.y - 4, 2, 2, lamp);
            return;
        }
        let side = |a, b, l, r| {
            [
                at(a, width, l),
                at(b, width, l),
                at(b, width, r),
                at(a, width, r),
            ]
        };
        let end = |w: i32, l, r| {
            [
                at(nose, -w, l),
                at(nose, w, l),
                at(nose, w, r),
                at(nose, -w, r),
            ]
        };
        let top = |a, b, w: i32| [at(a, -w, h), at(b, -w, h), at(b, w, h), at(a, w, h)];
        p.poly(
            &[
                at(-half, -width, 0),
                at(half, -width, 0),
                at(half, width, 0),
                at(-half, width, 0),
            ],
            0x323339,
        );
        p.poly(&side(-half, half, 1, h), body);
        p.poly(&end(width, 1, h), mix(body, dark, 55));
        p.poly(&top(-half, half, width), roof);
        p.poly(&side(-half, half, 3, 4), stripe);
        p.poly(&side(half - 5, half - 1, 5, h - 1), glass);
        if self.dy > 0 {
            p.poly(&end(width - 1, 4, h - 1), glass);
        }
        for a in [3 - half, half - 3] {
            let (x, y) = at(a, width, 1);
            p.ellipse(x, y, scaled(2, z).max(1), scaled(2, z).max(1), dark);
            let r = (0.82 * z).round() as i32;
            p.ellipse(x, y, r, r, 0xb8c3c7);
        }
        for b in [1 - width, width - 1] {
            let (x, y) = at(nose, b, 2);
            let c = if self.dy > 0 { 0xffedb1 } else { 0xff5441 };
            p.ellipse(x, y, z.round() as i32, z.round() as i32, c);
            if self.dy > 0 {
                sky.lamp(x, y, scaled(7, z));
            }
        }
        let line = |p: &mut Canvas, a, b, c, d, color| {
            let (x, y) = at(a, b, h + 1);
            let (u, v) = at(c, d, h + 1);
            p.line(x, y, u, v, color);
        };
        match self.service {
            0 => {
                for b in [-2, 2] {
                    line(p, -9, b, 3, b, 0xffe9be);
                }
                for a in [-8, -5, -2, 1] {
                    line(p, a, -2, a, 2, 0xbfcbd1);
                }
            }
            1 => {
                p.poly(&top(-6, -4, 2), glass);
                p.poly(&top(4, 6, 2), glass);
            }
            _ => {
                p.poly(&top(-6, 0, 1), stripe);
                p.poly(&top(-4, -2, 3), stripe);
            }
        }
        let bar = if self.service == 1 { 0 } else { half - 3 };
        line(p, bar, -3, bar, 3, dark);
        let radius = z.round().max(1.) as i32;
        for b in [-2, 2] {
            let (x, y) = at(bar, b, h + 2);
            let bulb = if self.flash == (b > 0) {
                0xff4438
            } else {
                0x41c9ff
            };
            p.ellipse(x, y, radius, radius, bulb);
            if bulb == lamp {
                p.pixel(x, y, 0xffffff);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t455_camera_turns_keep_the_vehicle_on_its_actual_segment() {
        let mut town = Town::blank();
        town.cells.fill(Cell {
            kind: Grass,
            level: 0,
        });
        let base = town.n * 6 + 6;
        let start = base + town.n;
        town.cells[base].kind = Project(catalog::find("police").unwrap());
        town.cells[start..=start + 4].fill(Cell {
            kind: Road,
            level: 0,
        });
        town.cells[base + 4] = Cell {
            kind: Home,
            level: 1,
        };
        town.recovery.crime.insert(base + 4);
        let mut stats = town.stats();
        stats.market.public_staff_fill = Some(1.);
        stats.powered.insert(base);
        town.rescue_until(0.25, &stats);
        for turn in 0..4 {
            let mut view = View {
                turn,
                zoom: 1.,
                ..View::default()
            };
            view.center_on(start);
            let scene = Scene {
                town: &town,
                stats: &stats,
                view,
                hover: None,
                tool: None,
                time: 0,
                hour: 12.,
                layer: 0,
                alerts: false,
                life: None,
            };
            let mut p = Canvas::new(390, 244);
            let cars = moving(&scene, &p);
            assert_eq!(cars.len(), 1);
            let vehicle = &cars[0];
            let (x, y) = scene.position(&p, start, 1);
            let (u, v) = scene.position(&p, start + 1, 1);
            assert_eq!(
                (vehicle.x, vehicle.y),
                (x + scaled(u - x, 0.6), y + scaled(v - y, 0.6))
            );
            let mut sky = light::Sky::new(&scene);
            vehicle.paint(&mut p, &mut sky, view.zoom);
            assert!(p.rgb.contains(&0x24395c));
            assert!(p.rgb.contains(&0x41c9ff));
        }
    }
}
