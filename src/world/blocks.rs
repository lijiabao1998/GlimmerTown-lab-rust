//! Group adjoining developed lots into rectangular streetscapes. Ownership is
//! derived in map order, independent of the camera, and never changes the town.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Block {
    pub w: usize,
    pub h: usize,
    pub level: u8,
    pub style: u32,
}
pub(super) fn style(t: &Town, i: usize) -> u32 {
    t.styles
        .get(&i)
        .copied()
        .map(u32::from)
        .unwrap_or_else(|| hash(t.seed ^ (i as u32).wrapping_mul(0x9e3779b9)) % 12)
}
fn detached(k: Kind, lv: u8, v: u32) -> bool {
    k == Home && lv == 1 && matches!(v, 0 | 10)
}

pub(crate) fn parcels(t: &Town) -> HashMap<usize, Block> {
    let n = t.n;
    let mut out = HashMap::new();
    // Only developed sites enter the pass, including on the 1,000² map.
    for i in t.occupied() {
        let Cell { kind, level } = t.cells[i];
        if !matches!(kind, Home | Shop | Factory)
            || level == 0
            || out.contains_key(&i)
            || t.towers.contains_key(&i)
        {
            continue;
        }
        let first = style(t, i);
        let mut b = Block {
            w: 1,
            h: 1,
            level: 1,
            style: first,
        };
        if !detached(kind, level, first) {
            let eligible = |dx: usize, dy: usize| {
                if i % n + dx >= n || i / n + dy >= n {
                    return false;
                }
                let j = i + dy * n + dx;
                let c = t.cells[j];
                c.kind == kind
                    && c.level > 0
                    && !out.contains_key(&j)
                    && !t.towers.contains_key(&j)
                    && t.anchor(j) == j
                    && !detached(kind, c.level, style(t, j))
            };
            let fits = |w: usize, h: usize| (0..h).all(|y| (0..w).all(|x| eligible(x, y)));
            let side = (1..=4).rev().find(|&s| fits(s, s)).unwrap_or(1);
            b.w = (side..=4).rev().find(|&w| fits(w, side)).unwrap_or(side);
            b.h = (side..=4).rev().find(|&h| fits(b.w, h)).unwrap_or(side);
            let cap = match (kind, level) {
                (Factory, _) => 2,
                (Home, 1) => 1,
                (Home, _) | (Shop, 1) => 2,
                _ => 4,
            };
            if b.w >= b.h || kind == Factory {
                b.h = b.h.min(cap);
            }
            if b.w < b.h || kind == Factory {
                b.w = b.w.min(cap);
            }
        }
        for y in 0..b.h {
            for x in 0..b.w {
                let j = i + y * n + x;
                if t.cells[j].level > b.level {
                    b.level = t.cells[j].level;
                    let v = style(t, j);
                    if v != 0 {
                        b.style = v;
                    }
                }
                if j != i {
                    out.insert(j, Block::default());
                }
            }
        }
        out.insert(i, b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terraces_and_sheds_cover_every_cell_once() {
        for (kind, lv, w, h) in [
            (Home, 1, 4, 1),
            (Home, 2, 4, 2),
            (Shop, 2, 4, 4),
            (Factory, 1, 2, 2),
        ] {
            let mut t = Town::generate(72, 777, 1);
            let mut cells = vec![];
            for y in 0..4 {
                for x in 0..4 {
                    let i = y * t.n + x;
                    t.cells[i] = Cell { kind, level: lv };
                    t.styles.insert(i, 2);
                    cells.push(i);
                }
            }
            t.rebuild_sites();
            let map = parcels(&t);
            let mut covered = Vec::new();
            for (&i, b) in &map {
                if b.w == 0 {
                    continue;
                }
                assert_eq!((b.w, b.h), (w, h));
                for dy in 0..b.h {
                    for dx in 0..b.w {
                        covered.push(i + dy * t.n + dx);
                    }
                }
            }
            covered.sort_unstable();
            assert_eq!(cells, covered);
        }
    }
}
