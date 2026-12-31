//! Integer lines on rectangular grids and fills along actual grid edges.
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
