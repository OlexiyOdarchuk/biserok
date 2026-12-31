//! Rectangular grids have a four-connected fill and integer line endpoints.
use crate::{editor::Editor, pattern::Point};
use std::collections::BTreeSet;

pub fn line(a: Point, b: Point) -> Vec<Point> {
    if a > b {
        let mut points = line(b, a);
        points.reverse();
        return points;
    }
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let steps = dx.max(dy.abs());
    if steps == 0 {
        return vec![a];
    }
    (0..=steps)
        .map(|i| {
            let advance = |d: i32| d.signum() * ((i * d.abs() + steps / 2) / steps);
            (a.0 + advance(dx), a.1 + advance(dy))
        })
        .collect()
}

pub fn region(editor: &Editor, start: Point) -> Vec<Point> {
    let source = editor.colors().get(&start);
    let mut seen = BTreeSet::new();
    let mut pending = vec![start];
    while let Some(p @ (x, y)) = pending.pop() {
        if editor.points().contains(&p) && editor.colors().get(&p) == source && seen.insert(p) {
            pending.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }
    seen.into_iter().collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Grid;
    #[test]
    fn inclusive_line_is_reversible() {
        let points = vec![(0, 0), (1, 1), (2, 1), (3, 2), (4, 2)];
        assert_eq!(line((0, 0), (4, 2)), points);
        assert_eq!(
            line((4, 2), (0, 0)),
            points.into_iter().rev().collect::<Vec<_>>()
        );
        assert_eq!(line((1, 1), (1, 1)), [(1, 1)]);
        assert_eq!(line((0, 2), (0, 0)), [(0, 2), (0, 1), (0, 0)]);
    }
    #[test]
    fn fill_stops_at_diagonal_and_edges() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(3, 3);
        e.create();
        e.stroke([(0, 1), (1, 0)], Some(2), None);
        e.finish_stroke();
        assert_eq!(region(&e, (0, 0)), [(0, 0)]);
        assert_eq!(region(&e, (1, 0)), [(1, 0)]);
        assert_eq!(region(&e, (2, 2)).len(), 6);
        assert!(region(&e, (-1, 0)).is_empty());
    }
}
