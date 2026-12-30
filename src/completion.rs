//! Local pattern suggestions. No mutation until a proposal is accepted.
use crate::pattern::{Ink, Point};
use std::collections::{BTreeMap, BTreeSet};

type Colors = BTreeMap<Point, usize>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Left,
    Down,
    Up,
    Right,
    Mirror,
}

pub struct Hint {
    pub kind: Kind,
    pub colors: Colors,
    pub next: Option<Point>,
}
impl Hint {
    pub fn apply(&self, ink: &mut Ink) {
        ink.finish();
        for (&p, &color) in &self.colors {
            if !ink.colors.contains_key(&p) {
                ink.paint(p, Some(color));
            }
        }
        ink.finish();
    }
}

pub fn suggest(points: &BTreeSet<Point>, colors: &Colors, width: i32, anchor: Point) -> Vec<Hint> {
    let mut choices = Vec::new();
    if !colors.contains_key(&anchor) {
        return choices;
    }
    for (vertical, kinds) in [
        (false, [Kind::Right, Kind::Left]),
        (true, [Kind::Down, Kind::Up]),
    ] {
        let mut row: Vec<_> = points
            .iter()
            .copied()
            .filter(|&(x, y)| {
                if vertical {
                    x == anchor.0
                } else {
                    y == anchor.1
                }
            })
            .collect();
        for kind in kinds {
            if let Some(hint) = repeat(points, colors, &row, anchor, kind)
                && !choices.iter().any(|h: &Hint| h.colors == hint.colors)
            {
                choices.push(hint);
            }
            row.reverse();
        }
    }
    // Fill missing partners in either half, even when the last bead is on the axis.
    let mut reflected = Colors::new();
    for (&(x, y), &color) in colors {
        let p = (width - x, y);
        if !colors.contains_key(&p) && points.contains(&p) {
            reflected.insert(p, color);
        }
    }
    if !reflected.is_empty() && !choices.iter().any(|h| h.colors == reflected) {
        choices.push(Hint {
            kind: Kind::Mirror,
            colors: reflected,
            next: None,
        });
    }
    choices
}

fn repeat(
    points: &BTreeSet<Point>,
    colors: &Colors,
    row: &[Point],
    anchor: Point,
    kind: Kind,
) -> Option<Hint> {
    let end = row.iter().position(|&p| p == anchor)? + 1;
    let (past, future) = row.split_at_checked(end)?;
    if colors.contains_key(future.first()?) {
        return None;
    }
    let samples: Vec<_> = past
        .iter()
        .rev()
        .map_while(|p| colors.get(p).copied())
        .collect();
    let period = (1..=samples.len() / 2).find(|&n| {
        if n == 1 {
            return samples
                .first()
                .is_some_and(|&c| samples.starts_with(&[c; 3]));
        }
        samples.get(..n) == samples.get(n..2 * n)
    })?;
    let cycle = samples.get(..period)?.iter().rev().cycle();
    let mut additions = Colors::new();
    let mut next = None;
    for (&p, &color) in future.iter().take(period).zip(cycle) {
        if colors.contains_key(&p) {
            break;
        }
        additions.insert(p, color);
        next = Some(p);
    }
    // Extend the tile to other rows only when the same translation aligns both copies.
    let vertical = matches!(kind, Kind::Up | Kind::Down);
    let axis = |(x, y): Point| if vertical { y } else { x };
    let shift = |(x, y): Point, d| if vertical { (x, y + d) } else { (x + d, y) };
    let delta = axis(anchor) - axis(*past.get(end - period - 1)?);
    let tile = past.get(end - period..)?;
    if tile.iter().zip(future).all(|(&a, &b)| shift(a, delta) == b) {
        for (&p, &color) in colors {
            let offset = (axis(anchor) - axis(p)) * delta.signum();
            let same_line = if vertical {
                p.0 == anchor.0
            } else {
                p.1 == anchor.1
            };
            if same_line || !(0..delta.abs()).contains(&offset) {
                continue;
            }
            let target = shift(p, delta);
            if colors.get(&shift(p, -delta)) == Some(&color)
                && points.contains(&target)
                && !colors.contains_key(&target)
            {
                additions.insert(target, color);
            }
        }
    }
    Some(Hint {
        kind,
        colors: additions,
        next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{Grid, HALF, Ink, Tier};
    fn row(values: &[usize]) -> Colors {
        values
            .iter()
            .enumerate()
            .map(|(x, &v)| ((x as i32, 0), v))
            .collect()
    }

    #[test]
    fn repeats_vertically_without_overwriting() {
        let p = Grid::Loom(1, 8).points();
        let colors = Colors::from([
            ((0, 2), 1),
            ((0, 3), 2),
            ((0, 4), 1),
            ((0, 5), 2),
            ((0, 7), 3),
        ]);
        let down = suggest(&p, &colors, 0, (0, 5));
        assert_eq!(down[0].kind, Kind::Down);
        assert_eq!(down[0].colors, Colors::from([((0, 6), 1)]));
        let up = suggest(&p, &colors, 0, (0, 2));
        assert_eq!(up[0].kind, Kind::Up);
        assert_eq!(up[0].colors, Colors::from([((0, 0), 1), ((0, 1), 2)]));
        let p = Grid::uniform(1, 3, 3).points();
        let colors = Colors::from([((HALF, 0), 1), ((HALF, 4), 1), ((HALF, 8), 1)]);
        let h = suggest(&p, &colors, 2 * HALF, (HALF, 8));
        assert_eq!(h[0].colors, Colors::from([((HALF, 12), 1)]));
    }
    #[test]
    fn repeats_both_ways_and_keeps_existing_colors() {
        let grid = Grid::Loom(9, 1);
        let p = grid.points();
        let mut colors = row(&[2, 4, 2, 4]);
        colors.insert((5, 0), 1);
        let h = suggest(&p, &colors, 8, (3, 0));
        assert_eq!(h[0].colors, Colors::from([((4, 0), 2)]));
        let colors = Colors::from([((3, 0), 2), ((4, 0), 4), ((5, 0), 2), ((6, 0), 4)]);
        let h = suggest(&p, &colors, 8, (3, 0));
        assert_eq!(h[0].colors, Colors::from([((1, 0), 2), ((2, 0), 4)]));
    }
    #[test]
    fn ignores_coincidences_and_clips_at_edges() {
        let p = Grid::Loom(5, 1).points();
        for sequence in [&[1, 1][..], &[1, 2, 1], &[1, 2, 2, 1], &[1, 2, 1, 2, 1]] {
            assert!(
                suggest(&p, &row(sequence), 4, (sequence.len() as i32 - 1, 0))
                    .iter()
                    .all(|h| h.kind == Kind::Mirror)
            );
        }
        let h = suggest(&p, &row(&[1, 2, 1, 2]), 4, (3, 0));
        assert_eq!(h[0].colors, Colors::from([((4, 0), 1)]));
        assert!(
            suggest(&p, &row(&[2, 2, 2]), 4, (2, 0))
                .iter()
                .any(|h| h.kind == Kind::Right)
        );
    }

    #[test]
    fn whole_tile_includes_only_confirmed_neighbors() {
        let p = Grid::Loom(6, 3).points();
        let mut c = row(&[0, 1, 0, 1]);
        c.extend([((0, 1), 2), ((2, 1), 2), ((0, 2), 3), ((2, 2), 4)]);
        let h = suggest(&p, &c, 5, (3, 0));
        assert_eq!(
            h[0].colors,
            Colors::from([((4, 0), 0), ((5, 0), 1), ((4, 1), 2)])
        );
    }
    #[test]
    fn symmetric_completion_uses_empty_slots_and_is_undoable() {
        let p = Grid::Loom(7, 1).points();
        let mut ink = Ink::default();
        ink.colors.extend(row(&[4, 3, 1, 2]));
        ink.colors.insert((5, 0), 0);
        let original = ink.colors.clone();
        let h = suggest(&p, &ink.colors, 6, (1, 0));
        assert_eq!(h[0].kind, Kind::Mirror);
        assert_eq!(h[0].colors, Colors::from([((4, 0), 1), ((6, 0), 4)]));
        assert_eq!(ink.colors, original);
        h[0].apply(&mut ink);
        assert_eq!(ink.colors.len(), 7);
        ink.undo(&mut Grid::Loom(9, 1));
        assert_eq!(ink.colors, original);
    }
    #[test]
    fn real_mesh_repeats_across_bridges_without_inventing_beads() {
        let g = Grid::Tiers(6, vec![Tier::new(5, 0), Tier::new(9, 3)]);
        let p = g.points();
        let c = Colors::from([
            ((HALF, 5), 1),
            ((3 * HALF, 5), 2),
            ((5 * HALF, 5), 1),
            ((7 * HALF, 5), 2),
        ]);
        let h = suggest(&p, &c, g.bounds().0, (7 * HALF, 5));
        assert_eq!(
            h[0].colors,
            Colors::from([((9 * HALF, 5), 1), ((11 * HALF, 5), 2)])
        );
        for hint in h {
            assert!(
                hint.colors
                    .keys()
                    .all(|q| p.contains(q) && !c.contains_key(q))
            );
        }
    }

    #[test]
    fn finishing_center_still_offers_the_unpainted_half() {
        let points = Grid::Loom(7, 1).points();
        let h = suggest(&points, &row(&[1, 2, 3, 4]), 6, (3, 0));
        assert_eq!(h.len(), 1);
        assert_eq!(
            h[0].colors,
            Colors::from([((4, 0), 3), ((5, 0), 2), ((6, 0), 1)])
        );
    }

    #[test]
    fn mirror_is_available_even_after_crossing_the_center() {
        let points = Grid::Loom(8, 1).points();
        let h = suggest(&points, &row(&[1, 2, 1, 2, 1]), 7, (4, 0));
        assert!(
            h.iter()
                .any(|hint| hint.kind == Kind::Mirror && hint.colors.len() == 3)
        );
    }
}
