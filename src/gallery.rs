//! Offline visual QA, invoked only by --gallery. The local reference extractor
//! supplies integer tile facts. No Lab pixels, scripts or saves are read here.
use crate::{
    canvas::Canvas,
    catalog,
    sim::{Cell, Kind, Town},
    world::{Scene, View},
};
use std::{error::Error, fs, path::Path};

type Check<T> = Result<T, Box<dyn Error>>;
type Tile = [u16; 9];
const N: usize = 72;
const DESKTOP: (i32, i32) = (1280, 800);
const VIEWS: [(&str, usize, usize, f32, f32); 8] = [
    ("mid_day", 36, 36, 0.75, 0.50),
    ("mid_night", 36, 36, 0.75, 0.02),
    ("near_day", 36, 36, 1.50, 0.50),
    ("near_night", 36, 36, 1.50, 0.02),
    ("home_day", 12, 12, 2.00, 0.50),
    ("home_dusk", 12, 12, 2.00, 0.73),
    ("home_night", 12, 12, 2.00, 0.02),
    ("far_day", 22, 44, 0.45, 0.50),
];

fn project(id: &str, size: usize) -> Check<Kind> {
    let k = catalog::find(id).ok_or_else(|| format!("Missing QA project {id}"))?;
    if catalog::get(k).size != size {
        return Err(format!("QA project {id} needs a {size}x{size} footprint").into());
    }
    Ok(Kind::Project(k))
}

fn building(k: u16, size: usize, i: usize) -> Check<Kind> {
    let id = match k {
        1 if size == 1 => return Ok(Kind::Home),
        2 if size == 1 => return Ok(Kind::Shop),
        3 if size == 1 => return Ok(Kind::Factory),
        22 => "farm",
        25 => "solar",
        33 if size == 2 => return Ok(Kind::Home),
        34 if size == 2 => return Ok(Kind::Shop),
        55 => "grandStation",
        105 if size == 3 => return Ok(Kind::Home),
        106 if size == 3 => return Ok(Kind::Shop),
        116 => "datacenter",
        123 => "shipyard",
        135 => "grandMedical",
        136 => "cultureComplex",
        139 => "hsrStation",
        143 => "solarFarm",
        165 => "containerLogistics",
        166 => "intermodalHub",
        174 => "containerPort",
        _ => return Err(format!("Unknown QA building {k} at {i}").into()),
    };
    project(id, size)
}

fn layout(tiles: &[Tile]) -> Check<(Town, String)> {
    if tiles.len() != N * N {
        return Err("Expected exactly 72x72 Lab tiles".into());
    }
    let mut city = Town::generate(N, 5_162_026, 3);
    city.day = 210_963;
    city.weather = 0;
    let mut notes = String::from(
        "Static QA fixture, not a simulation or a save.\nseed=5162026 day=210963 grid=72x72\n",
    );
    // The nine columns are terrain, tree, elevation, road class + 1 (0 for
    // none), rail, building kind, level, root footprint width, and water.
    for (i, &[base, tree, el, road, rail, k, lv, sz, water]) in tiles.iter().enumerate() {
        if base > 2
            || tree > 1
            || el > 1
            || rail > 1
            || water > 1
            || sz > 5
            || lv > 3
            || (k == 0 && (sz != 0 || lv != 0))
            || (k != 0 && (road != 0 || rail != 0))
            || (k != 0 && (sz == 0) != (lv == 0))
        {
            return Err(format!("Inconsistent QA tile {i}").into());
        }
        let (kind, level) = match (base, water, tree, el) {
            (0, _, _, _) | (_, 1, _, _) => (Kind::Water, 0),
            (_, _, 1, _) => (Kind::Tree, el as u8),
            (1, _, _, _) => (Kind::Grass, 1),
            (_, _, _, 1) => (Kind::Hill, 0),
            _ => (Kind::Grass, 0),
        };
        city.cells[i] = Cell { kind, level };
    }
    let arterial = project("art", 1)?;
    let highway = project("hwy", 1)?;
    let flyover = project("flyover", 1)?;
    let track = project("rail", 1)?;
    let (mut roads, mut elevated, mut rails) = (0, 0, 0);
    let mut covered = vec![false; tiles.len()];
    let (mut roots, mut rci) = (0, 0);
    for (i, t) in tiles.iter().enumerate() {
        if t[3] != 0 {
            let kind = match t[3] {
                4 => arterial,
                5 => highway,
                _ => return Err(format!("Unknown QA road at {i}").into()),
            };
            city.place(i, kind)?;
            roads += 1;
            // The bounded Lab QA layout elevates the surviving row-25 roads.
            if i / N == 25 {
                city.place(i, flyover)?;
                elevated += 1;
            }
        }
        if t[4] != 0 {
            city.place(i, track)?;
            rails += 1;
        }
        let size = t[7] as usize;
        if size == 0 {
            continue;
        }
        if i % N + size > N || i / N + size > N {
            return Err(format!("Off-grid QA root {i}").into());
        }
        let kind = building(t[5], size, i)?;
        let tower = size > 1 && matches!(kind, Kind::Home | Kind::Shop);
        if tower {
            city.towers.insert(i, size);
            notes.push_str(&format!(
                "tower k{} at ({},{}) {size}x{size} {kind:?} Lv.3\n",
                t[5],
                i % N,
                i / N
            ));
        }
        roots += 1;
        if size == 1 {
            rci += 1;
        }
        // Draw the exact footprint even for display-only structures that
        // would fail normal coastal siting or growth rules. No simulation runs.
        for dy in 0..size {
            for dx in 0..size {
                let j = i + dy * N + dx;
                if covered[j] || tiles[j][5] != t[5] || (i != j && tiles[j][7] != 0) {
                    return Err(format!("Overlapping or incomplete QA building at {j}").into());
                }
                covered[j] = true;
                let level = if tower {
                    3
                } else if size == 1 {
                    t[6] as u8
                } else {
                    (dy * size + dx) as u8
                };
                city.cells[j] = Cell { kind, level };
                if city.anchor(j) != i {
                    return Err(format!("Mismatched QA anchor at {j}").into());
                }
            }
        }
    }
    if covered.iter().zip(tiles).any(|(&b, t)| b != (t[5] != 0)) {
        return Err("Orphan QA building cell".into());
    }
    let used = covered.into_iter().filter(|&b| b).count();
    notes.push_str(&format!("buildings={roots} single={rci} occupied={used} roads={roads} elevated={elevated} rail={rails}\n"));
    if (roots, rci, used, roads, rails) != (945, 924, 1160, 451, 46) {
        return Err(format!("Wrong Lab fixture: {notes}").into());
    }
    if city.towers.len() != 8 {
        return Err("Expected 8 merged towers".into());
    }
    city.rebuild_sites();
    Ok((city, notes))
}

fn render(
    out: &Path,
    town: &Town,
    dimensions: (i32, i32),
    shot: (&str, usize, usize, f32, f32),
    showcase: bool,
) -> Check<()> {
    let (name, x, y, zoom, phase) = shot;
    let (w, h) = dimensions;
    let mut view = View {
        n: N,
        zoom,
        turn: 0,
        pan: (0, 0),
    };
    view.center_on(y * N + x);
    let mut stats = town.stats();
    // In the display fixture the Lab assigns both utilities to all roots, so
    // people live there. Its solar plants could not start a grid by themselves.
    if showcase {
        stats.served.fill(true);
        stats.pop = stats.pop.max(1);
    }
    let mut canvas = Canvas::new(w, h);
    Scene {
        town,
        stats: &stats,
        view,
        hover: None,
        tool: None,
        time: 0,
        hour: phase * 24.,
        layer: 0,
        alerts: false,
        life: None,
    }
    .draw(&mut canvas);
    let mut rgba = vec![0; (w * h * 4) as usize];
    canvas.rgba(&mut rgba);
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut png = enc.write_header()?;
    png.write_image_data(&rgba)?;
    png.finish()?;
    fs::write(out.join(format!("{name}.png")), bytes)?;
    Ok(())
}

fn run() -> Check<()> {
    let out = Path::new("target/aligned");
    fs::create_dir_all(out)?;
    let input = fs::read("target/reference/tiles.json")
        .map_err(|e| format!("Run qa/lab-reference.mjs first (tiles.json: {e})"))?;
    let tiles: Vec<Tile> = serde_json::from_slice(&input)?;
    let (mut city, mut notes) = layout(&tiles)?;
    let styles: Vec<(usize, u8)> = serde_json::from_slice(
        &fs::read("target/reference/styles.json")
            .map_err(|_| "Execute qa/lab-reference.mjs with --facts first")?,
    )?;
    for (i, v) in styles {
        if i >= city.cells.len() {
            return Err("Invalid style coordinate".into());
        }
        if matches!(city.cells[i].kind, Kind::Home | Kind::Shop | Kind::Factory) {
            city.styles.insert(i, v);
        }
    }
    // Compare independently constructed rectangles before drawing. The
    // reference geometry is a test oracle, never an input to the renderer.
    let blocks = crate::world::blocks::parcels(&city);
    let mut actual: Vec<_> = blocks
        .into_iter()
        .filter(|(_, b)| b.w > 0)
        .map(|(i, b)| [i, b.w, b.h, b.level as usize, b.style as usize])
        .collect();
    actual.sort_unstable();
    let expected: Vec<[usize; 5]> =
        serde_json::from_slice(&fs::read("target/reference/blocks.json")?)?;
    let missing = expected
        .iter()
        .filter(|b| actual.binary_search(b).is_err())
        .count();
    let summary = format!(
        "RCI blocks expected={} actual={} missing={}\n",
        expected.len(),
        actual.len(),
        missing
    );
    println!("{summary}");
    notes.push_str(&summary);
    if actual != expected {
        return Err("RCI partition mismatch".into());
    }
    for shot in VIEWS {
        render(out, &city, DESKTOP, shot, true)?;
        notes.push_str(&format!(
            "{} center=({},{}) zoom={} phase={} size=1280x800\n",
            shot.0, shot.1, shot.2, shot.3, shot.4
        ));
    }
    // Unlike the showcase this terrain comes entirely from the Rust generator.
    let fresh = Town::generate(N, 777, 0);
    for (name, dims) in [("new-city", DESKTOP), ("mobile", (390, 844))] {
        render(out, &fresh, dims, (name, 43, 40, 1., 0.38), false)?;
        notes.push_str(&format!("{name} seed=777 center=(43,40) zoom=1 phase=0.38 size={}x{} terrain only; initial daylight, browser UI excluded\n",dims.0,dims.1));
    }
    fs::write(out.join("layout.txt"), &notes)?;
    println!("{notes}");
    Ok(())
}

pub fn capture() -> Result<(), String> {
    run().map_err(|e| e.to_string())
}
