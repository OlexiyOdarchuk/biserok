//! Integer lines on rectangular grids and fills along actual grid edges.
use crate::{editor::Editor, pattern::Point};
use std::collections::BTreeSet;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    #[default]
    Line,
    Rectangle,
    Oval,
    Diamond,
}

impl Figure {
    // Both corners lie in the validated 300 by 300 rectangular grid.
    pub fn cells(self, a: Point, b: Point, solid: bool) -> Vec<Point> {
        if self == Self::Line {
            return line(a, b);
        }
        let (left, right) = (a.0.min(b.0), a.0.max(b.0));
        let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
        let w = i64::from(right - left + 1);
        let h = i64::from(bottom - top + 1);
        let inside = |x: i32, y: i32| {
            if x < left || x > right || y < top || y > bottom {
                return false;
            }
            // Twice the distance from the center avoids rounding half cells.
            let dx = i64::from((2 * x - left - right).abs());
            let dy = i64::from((2 * y - top - bottom).abs());
            match self {
                Self::Oval => (dx * h).pow(2) + (dy * w).pow(2) <= (w * h).pow(2),
                Self::Diamond => {
                    let rx = (w - 1) / 2;
                    let ry = (h - 1) / 2;
                    dx / 2 * ry + dy / 2 * rx <= rx * ry
                }
                _ => true,
            }
        };
        let mut result = Vec::new();
        for y in top..=bottom {
            for x in left..=right {
                if inside(x, y)
                    && (solid
                        || !inside(x - 1, y)
                        || !inside(x + 1, y)
                        || !inside(x, y - 1)
                        || !inside(x, y + 1))
                {
                    result.push((x, y));
                }
            }
        }
        result
    }
}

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
    crate::connections::Connections::new(editor).visit(start, |p| {
        editor.points().contains(&p) && editor.colors().get(&p) == source && seen.insert(p)
    });
    seen.into_iter().collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Grid;
    #[test]
    fn figures_include_both_corners_and_have_no_duplicate_cells() {
        for kind in [Figure::Rectangle, Figure::Diamond, Figure::Oval] {
            for solid in [true, false] {
                assert_eq!(kind.cells((4, 5), (4, 5), solid), [(4, 5)]);
                assert_eq!(kind.cells((0, 1), (0, 3), solid), [(0, 1), (0, 2), (0, 3)]);
                let pts = kind.cells((2, 1), (5, 6), solid);
                assert_eq!(pts, kind.cells((5, 6), (2, 1), solid));
                let set: BTreeSet<_> = pts.iter().copied().collect();
                assert_eq!(pts.len(), set.len());
                assert!(pts.iter().all(|&(x, y)| set.contains(&(7 - x, 7 - y))));
            }
        }
        assert_eq!(Figure::Rectangle.cells((0, 0), (4, 4), false).len(), 16);
        assert_eq!(Figure::Rectangle.cells((0, 0), (4, 4), true).len(), 25);
        assert_eq!(Figure::Diamond.cells((0, 0), (4, 4), false).len(), 8);
        assert_eq!(Figure::Diamond.cells((0, 0), (4, 4), true).len(), 13);
        assert_eq!(Figure::Oval.cells((0, 0), (4, 4), true).len(), 21);
        assert_eq!(Figure::Oval.cells((0, 0), (4, 4), false).len(), 12);
        assert_eq!(
            Figure::Rectangle.cells((0, 0), (299, 299), true).len(),
            90000
        );
    }
    #[test]
    fn mesh_fill_follows_diamond_edges_turns_and_manual_strands() {
        use crate::pattern::{HALF, Tier};
        let mut e = Editor::demo();
        e.draft = Grid::Tiers(
            2,
            vec![
                Tier {
                    turn: 2,
                    ..Tier::new(5, 0)
                },
                Tier::new(7, 2),
            ],
        );
        e.create();
        assert_eq!(region(&e, (HALF, 0)).len(), 15 + 2 + 4 + 23);
        assert!(e.add_strand((HALF, 13), 2, 1));
        e.stroke([(HALF, 13), (HALF + HALF / 3, 12)], Some(1), None);
        assert_eq!(region(&e, (HALF, 15)).len(), 4);
        e.stroke([(HALF, 14)], None, None);
        assert_eq!(region(&e, (HALF, 15)), [(HALF, 15)]);
    }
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
