use std::collections::{BTreeMap, BTreeSet};

pub type Point = (i32, i32);
#[derive(Clone, Copy, PartialEq)]
pub enum Grid {
    Mesh(i32, i32, i32),
    Loom(i32, i32),
}

impl Grid {
    pub fn points(self) -> BTreeSet<Point> {
        let mut points = BTreeSet::new();
        match self {
            Self::Mesh(w @ 1..=60, h @ 1..=12, s @ 2..=10) => {
                let r = s - 1;
                for x in 0..w {
                    for y in 0..h {
                        for dx in -r..=r {
                            let dy = r - dx.abs();
                            for offset in [dy, -dy] {
                                points.insert(((2 * x + 1) * r + dx, (2 * y + 1) * r + offset));
                            }
                        }
                    }
                }
            }
            Self::Loom(w @ 1..=300, h @ 1..=300) => {
                points.extend((0..w).flat_map(|x| (0..h).map(move |y| (x, y))));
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
    pub fn dimensions(self, x: i32, y: i32, clasp: i32) -> (i64, i64) {
        let scale = |n: i32, step: i32| i64::from(n) * i64::from(step);
        match self {
            Self::Mesh(w, h, _) => (scale(w, x) + i64::from(clasp), scale(h, y)),
            Self::Loom(w, h) => (scale(w, x), scale(h, y) + i64::from(clasp)),
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod checks;
