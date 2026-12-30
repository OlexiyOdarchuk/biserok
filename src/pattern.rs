use std::collections::{BTreeMap, BTreeSet};

pub type Point = (i32, i32);
// The least common multiple of 1..=9 keeps every half-diamond exact.
pub const HALF: i32 = 2520;
#[derive(Clone, Copy, PartialEq)]
pub struct Tier {
    pub size: i32,
    pub bridge: i32,
}
impl Tier {
    pub fn new(size: i32, bridge: i32) -> Self {
        Self { size, bridge }
    }
}

#[derive(Clone, PartialEq)]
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

type Stroke = BTreeMap<Point, Option<usize>>;
#[derive(Default)]
pub struct Ink {
    pub colors: BTreeMap<Point, usize>,
    current: Stroke,
    history: Vec<Stroke>,
}
impl Ink {
    pub fn stroke(&mut self, p: Point, color: Option<usize>, width: i32, mirror: bool) {
        self.paint(p, color);
        if mirror {
            self.paint((width - p.0, p.1), color);
        }
    }
    pub fn paint(&mut self, p: Point, color: Option<usize>) {
        self.current
            .entry(p)
            .or_insert_with(|| self.colors.get(&p).copied());
        if let Some(c) = color {
            self.colors.insert(p, c);
        } else {
            self.colors.remove(&p);
        }
    }
    pub fn finish(&mut self) {
        if !self.current.is_empty() {
            self.history.push(std::mem::take(&mut self.current));
        }
    }
    pub fn undo(&mut self) {
        self.finish();
        if let Some(stroke) = self.history.pop() {
            for (p, c) in stroke {
                self.paint(p, c);
            }
            self.current.clear();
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
            Self::Loom(w, h) => (scale(*w, x), scale(*h, y) + i64::from(clasp)),
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod checks;
