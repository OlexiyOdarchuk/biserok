//! Local pattern suggestions. No mutation until a proposal is accepted.
use crate::pattern::{Ink, Point};
use std::collections::{BTreeMap, BTreeSet};

type Colors = BTreeMap<Point, usize>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Left,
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
    let mut row: Vec<_> = points
        .iter()
        .copied()
        .filter(|&(_, y)| y == anchor.1)
        .collect();
    for kind in [Kind::Right, Kind::Left] {
        if let Some(hint) = repeat(points, colors, &row, anchor, kind) {
            choices.push(hint);
        }
        row.reverse();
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
    let dx = anchor.0 - past.get(end - period - 1)?.0;
    let tile = past.get(end - period..)?;
    if tile.iter().zip(future).all(|(a, b)| a.0 + dx == b.0) {
        for (&(x, y), &color) in colors {
            let offset = (anchor.0 - x) * dx.signum();
            if y == anchor.1 || !(0..dx.abs()).contains(&offset) {
                continue;
            }
            let target = (x + dx, y);
            if colors.get(&(x - dx, y)) == Some(&color)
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
mod tests;
