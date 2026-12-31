use std::collections::{BTreeMap, BTreeSet};

pub type Point = (i32, i32);
// The least common multiple of 1..=9 keeps every half-diamond exact.
pub const HALF: i32 = 2520;
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq)]
pub struct Tier {
    pub size: i32,
    // Signed number of additional diamonds on each side of the neckline.
    #[serde(default)]
    pub pairs: i8,
    pub bridge: i32,
    #[serde(default, skip_serializing_if = "skip_zero")]
    pub turn: u8,
}
fn skip_zero(n: &u8) -> bool {
    *n == 0
}
impl Tier {
    pub fn width(self, neck: i32) -> i32 {
        neck + 2 * i32::from(self.pairs)
    }
    pub fn neck_range(tiers: &[Self]) -> (i32, i32) {
        tiers.iter().fold((1, 60), |(low, high), tier| {
            let extra = 2 * i32::from(tier.pairs);
            (low.max(1 - extra), high.min(60 - extra))
        })
    }
    pub fn new(size: i32, bridge: i32) -> Self {
        Self {
            size,
            pairs: 0,
            bridge,
            turn: 0,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
pub enum Grid {
    Tiers(i32, Vec<Tier>),
    Loom(i32, i32),
    Free(i32, i32),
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
    pub fn neck_offset(&self) -> i32 {
        match self {
            Self::Tiers(_, rows) => {
                rows.iter()
                    .map(|t| i32::from(t.pairs))
                    .max()
                    .unwrap_or(0)
                    .max(0)
                    * 2
                    * HALF
            }
            _ => 0,
        }
    }
    pub fn bounds(&self) -> Point {
        match self {
            Self::Loom(w, h) | Self::Free(w, h) => (w - 1, h - 1),
            Self::Tiers(w, rows) => (
                2 * w * HALF + 2 * self.neck_offset(),
                rows.iter()
                    .map(|r| r.size - 1 + r.bridge + i32::from(r.bridge > 0))
                    .sum(),
            ),
        }
    }

    // Emit the same segments for geometry, fill and connectivity diagnostics.
    pub fn mesh_edges(&self, mut edge: impl FnMut(Point, Point)) {
        let Self::Tiers(w, rows) = self else { return };
        if !(1..=60).contains(w)
            || rows.len() > 12
            || rows.iter().enumerate().any(|(i, t)| {
                !(3..=19).contains(&t.size)
                    || t.size % 2 == 0
                    || !(0..=100).contains(&t.bridge)
                    || (i == 0 && (t.bridge != 0 || t.pairs != 0))
                    || !(1..=60).contains(&t.width(*w))
                    || t.turn > 8
                    || (i > 0 && t.turn > 0)
            })
        {
            return;
        }
        let mut top = 0;
        let mut previous = 0..0;
        let offset = self.neck_offset() / (2 * HALF);
        for t in rows {
            let r = t.size / 2;
            let left = offset - i32::from(t.pairs);
            let span = left..left + t.width(*w);
            let start = top + t.bridge + i32::from(t.bridge > 0);
            for x in span.clone() {
                let center = (2 * x + 1) * HALF;
                if t.turn > 0 && x + 1 < span.end {
                    let spacing = 2 * HALF / (i32::from(t.turn) + 1);
                    for n in 0..=i32::from(t.turn) {
                        edge((center + n * spacing, 0), (center + (n + 1) * spacing, 0));
                    }
                }
                if previous.contains(&x) {
                    for y in top..start {
                        edge((center, y), (center, y + 1));
                    }
                }
                for side in [-1, 1] {
                    let bead = |y: i32| (center + side * (r - (y - r).abs()) * HALF / r, start + y);
                    for y in 0..2 * r {
                        edge(bead(y), bead(y + 1));
                    }
                }
            }
            previous = span;
            top = start + 2 * r;
        }
    }
    pub fn points(&self) -> BTreeSet<Point> {
        let mut points = BTreeSet::new();
        match self {
            Self::Tiers(..) => self.mesh_edges(|a, b| {
                points.insert(a);
                points.insert(b);
            }),
            Self::Loom(w, h) | Self::Free(w, h)
                if (1..=300).contains(w) && (1..=300).contains(h) =>
            {
                points.extend((0..*w).flat_map(|x| (0..*h).map(move |y| (x, y))));
            }
            _ => {}
        }
        points
    }
}

pub type Strands = BTreeMap<i32, u16>;

pub fn bottom(points: &BTreeSet<Point>, x: i32) -> Option<i32> {
    points
        .range((x, 0)..=(x, i32::MAX))
        .next_back()
        .map(|p| p.1)
}

pub fn attach(points: &mut BTreeSet<Point>, strands: &Strands) -> bool {
    for (&x, &count) in strands {
        let Some(y) = bottom(points, x) else {
            return false;
        };
        if !(1..=100).contains(&count) {
            return false;
        }
        points.extend((1..=i32::from(count)).map(|n| (x, y + n)));
    }
    true
}

struct Change {
    state: u64,
    swatch: Option<(usize, crate::palette::Swatch)>,
    paint: Stroke,
    shape: Option<(Grid, Strands)>,
}
type Stroke = BTreeMap<Point, Option<usize>>;
#[derive(Default)]
pub struct Ink {
    pub palette: crate::palette::Palette,
    pub colors: BTreeMap<Point, usize>,
    pub strands: Strands,
    current: Stroke,
    next_state: u64,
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
    pub fn set_swatch(&mut self, i: usize, next: crate::palette::Swatch) -> bool {
        if !next.valid() || self.palette.0.get(i).is_none_or(|s| s == &next) {
            return false;
        }
        self.finish();
        let Some(slot) = self.palette.0.get_mut(i) else {
            return false;
        };
        let old = std::mem::replace(slot, next);
        self.future.clear();
        self.next_state += 1;
        self.history.push(Change {
            state: self.next_state,
            swatch: Some((i, old)),
            paint: Stroke::new(),
            shape: None,
        });
        true
    }
    pub fn finish(&mut self) {
        self.record(None);
    }
    pub fn finish_shape(&mut self, previous: Grid, strands: Strands) {
        let old = std::mem::replace(&mut self.strands, strands);
        self.record(Some((previous, old)));
    }
    fn record(&mut self, shape: Option<(Grid, Strands)>) {
        self.current
            .retain(|p, old| self.colors.get(p).copied() != *old);
        if !self.current.is_empty() || shape.is_some() {
            self.future.clear();
            self.next_state += 1;
            self.history.push(Change {
                state: self.next_state,
                swatch: None,
                paint: std::mem::take(&mut self.current),
                shape,
            });
        }
    }
    // A new edit after undo must never reuse the discarded branch’s id.
    pub fn saved_position(&self) -> Option<u64> {
        self.current
            .is_empty()
            .then(|| self.history.last().map_or(0, |change| change.state))
    }
    pub fn history_buttons(&self) -> (bool, bool) {
        (
            !self.history.is_empty() || !self.current.is_empty(),
            self.current.is_empty() && !self.future.is_empty(),
        )
    }
    pub fn undo(&mut self, grid: &mut Grid) -> bool {
        self.finish();
        let Some(mut change) = self.history.pop() else {
            return false;
        };
        self.exchange(grid, &mut change);
        self.future.push(change);
        true
    }
    pub fn redo(&mut self, grid: &mut Grid) -> bool {
        self.finish();
        let Some(mut change) = self.future.pop() else {
            return false;
        };
        self.exchange(grid, &mut change);
        self.history.push(change);
        true
    }
    // Swap only the affected positions, including displaced strands.
    fn exchange(&mut self, grid: &mut Grid, change: &mut Change) {
        if let Some((i, old)) = &mut change.swatch
            && let Some(slot) = self.palette.0.get_mut(*i)
        {
            std::mem::swap(slot, old);
        }
        for (&p, old) in &mut change.paint {
            *old = match *old {
                Some(c) => self.colors.insert(p, c),
                None => self.colors.remove(&p),
            };
        }
        if let Some((previous, strands)) = &mut change.shape {
            std::mem::swap(previous, grid);
            std::mem::swap(strands, &mut self.strands);
        }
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
            Self::Loom(w, h) | Self::Free(w, h) => (scale(*w, x), scale(*h, y) + i64::from(clasp)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_tiers_share_only_matching_vertices_and_neck_stays_fixed() {
        let top = Tier::new(5, 0);
        let mut bottom = Tier::new(5, 0);
        bottom.pairs = 1;
        let grid = Grid::Tiers(3, vec![top, bottom]);
        let points = grid.points();
        assert_eq!(grid.bounds(), (10 * HALF, 8));
        assert_eq!(points.len(), 22 + 36 - 3);
        assert_eq!(grid.dimensions(120, 90, 200), (560, 180));
        for &(x, y) in &points {
            assert!(points.contains(&(10 * HALF - x, y)));
        }
        assert_eq!(points.iter().filter(|p| p.1 == 0).count(), 3);
        assert_eq!(points.iter().filter(|p| p.1 == 4).count(), 5);
        bottom.bridge = 2;
        let points = Grid::Tiers(3, vec![top, bottom]).points();
        assert_eq!(points.len(), 22 + 36 + 6);
        for y in [5, 6] {
            let columns: Vec<_> = points.iter().filter(|p| p.1 == y).map(|p| p.0).collect();
            assert_eq!(columns, [3 * HALF, 5 * HALF, 7 * HALF]);
        }
        bottom.pairs = -1;
        assert_eq!(Grid::Tiers(3, vec![top, bottom]).points().len(), 22 + 8 + 2);
        for pairs in [-128, -2, 29, 127] {
            bottom.pairs = pairs;
            assert!(Grid::Tiers(3, vec![top, bottom]).points().is_empty());
        }
        bottom.pairs = 1;
        assert!(
            Grid::Tiers(3, vec![Tier { pairs: 1, ..top }, bottom])
                .points()
                .is_empty()
        );
    }
    #[test]
    fn turns_bridge_only_the_top_row() {
        let mut first = Tier::new(5, 0);
        first.turn = 2;
        let p = Grid::Tiers(3, vec![first, Tier::new(5, 0)]).points();
        let x = HALF + 2 * HALF / 3;
        assert!(p.contains(&(x, 0)) && p.contains(&(5 * HALF - 2 * HALF / 3, 0)));
        assert!(!p.contains(&(x, 4)));
        assert_eq!(p.len(), Grid::uniform(3, 2, 3).points().len() + 4);
        assert!(Grid::Tiers(1, vec![first, first]).points().is_empty());
    }
    #[test]
    fn free_canvas_has_no_predetermined_diamond() {
        assert_eq!(Grid::Free(6, 5).points().len(), 30);
        assert!(Grid::Free(301, 1).points().is_empty());
    }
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
