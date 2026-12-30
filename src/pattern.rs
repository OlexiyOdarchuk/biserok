use std::collections::{BTreeMap, BTreeSet};

pub type Point = (i32, i32);
// The least common multiple of 1..=9 keeps every half-diamond exact.
pub const HALF: i32 = 2520;
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq)]
pub struct Tier {
    pub size: i32,
    pub bridge: i32,
}
impl Tier {
    pub fn new(size: i32, bridge: i32) -> Self {
        Self { size, bridge }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
pub enum Grid {
    Tiers(i32, Vec<Tier>),
    Loom(i32, i32),
}

impl Grid {
    pub fn uniform(w: i32, h: i32, side: i32) -> Self {
        let rows = if (1..=12).contains(&h) && (2..=10).contains(&side) {
            vec![Tier::new(2 * side - 1, 0); h as usize]
        } else {
            vec![]
        };
        Self::Tiers(w, rows)
    }
    pub fn bounds(&self) -> Point {
        match self {
            Self::Loom(w, h) => (w - 1, h - 1),
            Self::Tiers(w, rows) => (
                2 * w * HALF,
                rows.iter()
                    .map(|r| r.size - 1 + r.bridge + i32::from(r.bridge > 0))
                    .sum(),
            ),
        }
    }

    pub fn points(&self) -> BTreeSet<Point> {
        let mut points = BTreeSet::new();
        match self {
            Self::Tiers(w, rows) if (1..=60).contains(w) && rows.len() <= 12 => {
                let mut top = 0;
                for (i, t) in rows.iter().enumerate() {
                    if !(3..=19).contains(&t.size)
                        || t.size % 2 == 0
                        || !(0..=100).contains(&t.bridge)
                        || (i == 0 && t.bridge != 0)
                    {
                        return BTreeSet::new();
                    }
                    let r = t.size / 2;
                    for x in 0..*w {
                        let center = (2 * x + 1) * HALF;
                        for n in 1..=t.bridge {
                            points.insert((center, top + n));
                        }
                        let mid = top + t.bridge + i32::from(t.bridge > 0) + r;
                        for dx in -r..=r {
                            let dy = r - dx.abs();
                            for y in [mid - dy, mid + dy] {
                                points.insert((center + dx * HALF / r, y));
                            }
                        }
                    }
                    top += 2 * r + t.bridge + i32::from(t.bridge > 0);
                }
            }
            Self::Loom(w, h) if (1..=300).contains(w) && (1..=300).contains(h) => {
                points.extend((0..*w).flat_map(|x| (0..*h).map(move |y| (x, y))));
            }
            _ => {}
        }
        points
    }
}

enum Change {
    Paint(Stroke),
    Extend(Grid),
}
type Stroke = BTreeMap<Point, Option<usize>>;
#[derive(Default)]
pub struct Ink {
    pub colors: BTreeMap<Point, usize>,
    current: Stroke,
    history: Vec<Change>,
    future: Vec<Change>,
}
impl Ink {
    pub fn stroke(&mut self, p: Point, color: Option<usize>, width: i32, mirror: bool) -> bool {
        let mut changed = self.paint(p, color);
        if mirror {
            changed |= self.paint((width - p.0, p.1), color);
        }
        changed
    }
    pub fn paint(&mut self, p: Point, color: Option<usize>) -> bool {
        if self.colors.get(&p).copied() == color {
            return false;
        }
        self.current
            .entry(p)
            .or_insert_with(|| self.colors.get(&p).copied());
        if let Some(c) = color {
            self.colors.insert(p, c);
        } else {
            self.colors.remove(&p);
        }
        true
    }
    pub fn finish(&mut self) {
        self.current
            .retain(|p, old| self.colors.get(p).copied() != *old);
        if !self.current.is_empty() {
            self.future.clear();
            self.history
                .push(Change::Paint(std::mem::take(&mut self.current)));
        }
    }
    pub fn record_extension(&mut self, previous: Grid) {
        self.finish();
        self.future.clear();
        self.history.push(Change::Extend(previous));
    }
    pub fn undo(&mut self, grid: &mut Grid) -> bool {
        self.finish();
        Self::exchange(&mut self.colors, grid, &mut self.history, &mut self.future)
    }
    pub fn redo(&mut self, grid: &mut Grid) -> bool {
        self.finish();
        Self::exchange(&mut self.colors, grid, &mut self.future, &mut self.history)
    }
    // Swapping the stored values makes the same command its own inverse.
    fn exchange(
        colors: &mut BTreeMap<Point, usize>,
        grid: &mut Grid,
        from: &mut Vec<Change>,
        to: &mut Vec<Change>,
    ) -> bool {
        let Some(mut change) = from.pop() else {
            return false;
        };
        match &mut change {
            Change::Paint(stroke) => {
                for (&p, old) in stroke {
                    *old = match *old {
                        Some(c) => colors.insert(p, c),
                        None => colors.remove(&p),
                    };
                }
            }
            Change::Extend(previous) => std::mem::swap(previous, grid),
        }
        to.push(change);
        true
    }
}

// All measurements use tenths of a millimeter so exact fits stay exact.
pub fn fit(target: i32, clasp: i32, pitch: i32) -> Option<(i32, i32)> {
    if clasp < 0 || target <= clasp || pitch <= 0 {
        return None;
    }
    let span = target - clasp;
    let lower = span / pitch;
    Some((lower.max(1), lower + i32::from(span % pitch != 0)))
}

impl Grid {
    pub fn dimensions(&self, x: i32, y: i32, clasp: i32) -> (i64, i64) {
        let scale = |n: i32, step: i32| i64::from(n) * i64::from(step);
        match self {
            Self::Tiers(w, rows) => (scale(*w, x) + i64::from(clasp), scale(rows.len() as i32, y)),
            Self::Loom(w, h) => (scale(*w, x), scale(*h, y) + i64::from(clasp)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_vertices_are_unique() {
        assert_eq!(Grid::uniform(1, 1, 3).points().len(), 8);
        assert_eq!(Grid::uniform(2, 1, 3).points().len(), 15);
        assert_eq!(Grid::uniform(2, 2, 3).points().len(), 28);
    }

    #[test]
    fn counts_match_independent_formula() {
        for w in 1..10 {
            for h in 1..6 {
                for side in 2..8 {
                    let n = 4 * (side - 1) * w * h - (w - 1) * h - (h - 1) * w;
                    assert_eq!(Grid::uniform(w, h, side).points().len(), n as usize);
                }
                assert_eq!(Grid::Loom(w, h).points().len(), (w * h) as usize);
            }
        }
    }

    #[test]
    fn invalid_parameters_are_rejected() {
        for grid in [
            Grid::uniform(0, 2, 3),
            Grid::uniform(1, 2, 1),
            Grid::Loom(2, 0),
            Grid::Loom(i32::MAX, 2),
        ] {
            assert!(grid.points().is_empty());
        }
    }

    #[test]
    fn one_stroke_undo_restores_original() {
        let mut ink = Ink::default();
        ink.paint((1, 1), Some(3));
        ink.paint((1, 1), Some(4));
        ink.paint((2, 1), Some(2));
        ink.finish();
        ink.paint((1, 1), None);
        ink.finish();
        ink.undo(&mut Grid::Loom(7, 3));
        assert_eq!(ink.colors.get(&(1, 1)), Some(&4));
        ink.undo(&mut Grid::Loom(7, 3));
        assert!(ink.colors.is_empty());
    }

    #[test]
    fn fitting_clasp_and_neighboring_sizes() {
        assert_eq!(fit(3600, 200, 120), Some((28, 29)));
        assert_eq!(fit(2010, 0, 20), Some((100, 101)));
        assert_eq!(fit(2000, 0, 20), Some((100, 100)));
        assert_eq!(fit(10, 0, 20), Some((1, 1)));
        assert_eq!(fit(10, 10, 20), None);
        assert_eq!(fit(10, 11, 20), None);
        assert_eq!(fit(10, 0, 0), None);
        assert_eq!(fit(10, -1, 20), None);
    }

    #[test]
    fn size_uses_calibrated_axes_and_adds_clasp_once() {
        assert_eq!(Grid::Loom(20, 100).dimensions(15, 20, 0), (300, 2000));
        assert_eq!(
            Grid::uniform(28, 4, 4).dimensions(120, 90, 200),
            (3560, 360)
        );
        assert_eq!(Grid::Loom(20, 100).dimensions(15, 20, 200), (300, 2200));
    }

    #[test]
    fn mixed_tiers_share_tips_and_stretch_vertically() {
        let g = Grid::Tiers(2, vec![Tier::new(5, 0), Tier::new(7, 0), Tier::new(9, 0)]);
        let p = g.points();
        assert_eq!(p.len(), (15 + 23 + 31) - 4);
        assert_eq!(g.bounds(), (4 * HALF, 18));
        for y in [0, 4, 10, 18] {
            assert!(p.contains(&(HALF, y)) && p.contains(&(3 * HALF, y)));
        }
        for &(x, y) in &p {
            assert!(p.contains(&(4 * HALF - x, y)));
        }
    }

    #[test]
    fn connectors_count_only_inserted_beads() {
        let g = Grid::Tiers(2, vec![Tier::new(5, 0), Tier::new(7, 3)]);
        let p = g.points();
        assert_eq!(p.len(), 15 + 23 + 6);
        assert_eq!(g.bounds(), (4 * HALF, 14));
        for y in 5..=7 {
            assert_eq!(p.iter().filter(|(_, row)| *row == y).count(), 2);
            assert!(p.contains(&(HALF, y)));
        }
        for t in [Tier::new(6, 0), Tier::new(7, -1), Tier::new(1, 0)] {
            assert!(Grid::Tiers(1, vec![t]).points().is_empty());
        }
    }

    #[test]
    fn mirror_stroke_is_one_action() {
        let mut ink = Ink::default();
        ink.stroke((1, 2), Some(2), 6, true);
        ink.stroke((3, 2), Some(3), 6, true);
        ink.finish();
        assert_eq!(ink.colors.len(), 3);
        assert_eq!(ink.colors.get(&(5, 2)), Some(&2));
        ink.undo(&mut Grid::Loom(7, 3));
        assert!(ink.colors.is_empty());
    }
}
