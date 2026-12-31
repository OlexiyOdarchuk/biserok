//! Resizing preserves bead coordinates for shared tiers. A strand's identity
//! is its column and distance from the base, even when its new range overlaps
//! the previous grid or its own old positions.
use super::Editor;
use crate::pattern::{Grid, Point, Strands, attach, bottom};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Replace,
    Extend,
    Crop { lost: usize },
}
pub struct Preview {
    grid: Grid,
    revision: u64,
    pub action: Action,
    pub points: BTreeSet<Point>,
    pub colors: BTreeMap<Point, usize>,
    strands: Strands,
}
impl Preview {
    pub fn current(&self, e: &Editor) -> bool {
        self.grid == e.draft && self.revision == e.revision
    }
}
fn compatible(old: &Grid, new: &Grid) -> bool {
    match (old, new) {
        (Grid::Loom(..), Grid::Loom(..)) | (Grid::Free(..), Grid::Free(..)) => true,
        (Grid::Tiers(_, a), Grid::Tiers(_, b)) => a
            .iter()
            .zip(b)
            .all(|(a, b)| a.size == b.size && a.bridge == b.bridge),
        _ => false,
    }
}
impl Editor {
    pub fn resize_preview(&self) -> Preview {
        let mut next = Preview {
            grid: self.draft.clone(),
            revision: self.revision,
            action: Action::Replace,
            points: self.draft.points(),
            colors: BTreeMap::new(),
            strands: Strands::new(),
        };
        if !self.previewing() || next.points.is_empty() || !compatible(&self.grid, &self.draft) {
            return next;
        }
        let shift = self.draft.neck_offset() - self.grid.neck_offset();
        let mut changes = BTreeMap::new();
        for (&x, &count) in self.strands() {
            if let Some(old) = bottom(self.points(), x) {
                let base = bottom(&next.points, x + shift);
                if base.is_some() {
                    next.strands.insert(x + shift, count);
                }
                changes.insert(x, (old - i32::from(count), base));
            }
        }
        for (&(x, y), &c) in self.colors() {
            if let Some(&(base, new)) = changes.get(&x)
                && y > base
            {
                if let Some(new) = new {
                    next.colors.insert((x + shift, new + (y - base)), c);
                }
            } else if next.points.contains(&(x + shift, y)) {
                next.colors.insert((x + shift, y), c);
            }
        }
        let shortened = self.grid.bounds().0 > self.draft.bounds().0
            || self.grid.bounds().1 > self.draft.bounds().1;
        let tier_reduced = match (&self.grid, &self.draft) {
            (Grid::Tiers(w, a), Grid::Tiers(v, b)) => a.iter().zip(b).any(|(old, new)| {
                old.width(*w) > new.width(*v) || (old.turn != 0 && old.turn != new.turn)
            }),
            _ => false,
        };
        let lost = self.colors().len() - next.colors.len();
        if attach(&mut next.points, &next.strands) {
            next.action = if shortened
                || tier_reduced
                || lost > 0
                || self.strands().len() != next.strands.len()
            {
                Action::Crop { lost }
            } else {
                Action::Extend
            };
        }
        next
    }
    pub fn extend(&mut self) -> bool {
        self.resize(false)
    }
    pub fn crop(&mut self) -> bool {
        self.resize(true)
    }
    fn resize(&mut self, cropping: bool) -> bool {
        let Preview {
            points,
            colors,
            action,
            strands,
            ..
        } = self.resize_preview();
        if !matches!(
            (action, cropping),
            (Action::Extend, false) | (Action::Crop { .. }, true)
        ) {
            return false;
        }
        self.commit_resize(points, colors, strands);
        true
    }
    pub fn can_grow_top(&self) -> bool {
        !self.previewing()
            && match &self.grid {
                Grid::Tiers(_, tiers) => tiers.len() < 12,
                Grid::Loom(_, h) | Grid::Free(_, h) => *h < 300,
            }
    }
    pub fn grow_top(&mut self) -> bool {
        if !self.can_grow_top() {
            return false;
        }
        let mut next = self.grid.clone();
        let offset = match &mut next {
            Grid::Loom(_, h) | Grid::Free(_, h) => {
                *h += 1;
                1
            }
            Grid::Tiers(_, tiers) => {
                let Some(first) = tiers.first_mut() else {
                    return false;
                };
                let top = *first;
                first.turn = 0;
                tiers.insert(0, top);
                top.size - 1
            }
        };
        let mut points = next.points();
        let strands = self.strands().clone();
        if !attach(&mut points, &strands) {
            return false;
        }
        let mut colors = BTreeMap::new();
        for (&(x, y), &color) in self.colors() {
            // Beads between the upper tips stay on the new neckline.
            let turn = matches!(next, Grid::Tiers(..))
                && y == 0
                && x % (2 * crate::pattern::HALF) != crate::pattern::HALF;
            let p = (x, if turn { 0 } else { y + offset });
            if !points.contains(&p) || colors.insert(p, color).is_some() {
                return false;
            }
        }
        self.draft = next;
        self.commit_resize(points, colors, strands);
        true
    }
    fn commit_resize(
        &mut self,
        points: BTreeSet<Point>,
        colors: BTreeMap<Point, usize>,
        strands: Strands,
    ) {
        self.ink.finish();
        let previous: Vec<_> = self
            .colors()
            .keys()
            .filter(|p| !colors.contains_key(p))
            .copied()
            .collect();
        for p in previous {
            self.ink.paint(p, None);
        }
        for (p, c) in colors {
            self.ink.paint(p, Some(c));
        }
        self.ink.finish_shape(self.grid.clone(), strands);
        self.revision += 1;
        self.grid.clone_from(&self.draft);
        self.points = points;
        self.clear_suggestions();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{HALF, Tier};
    #[test]
    fn adding_space_above_moves_ink_and_strands_as_one_undoable_edit() {
        for grid in [Grid::Loom(3, 2), Grid::Free(3, 2), Grid::uniform(3, 2, 3)] {
            let mut e = Editor::demo();
            e.draft = grid.clone();
            e.create();
            if matches!(grid, Grid::Tiers(..)) {
                assert!(e.add_strand((HALF, 8), 3, 2));
            }
            e.stroke(e.points().clone(), Some(1), None);
            e.finish_stroke();
            let old = e.colors().clone();
            let offset = if matches!(grid, Grid::Tiers(..)) {
                4
            } else {
                1
            };
            assert!(e.grow_top());
            assert_eq!(e.colors().len(), old.len());
            for (&(x, y), c) in &old {
                assert_eq!(e.colors().get(&(x, y + offset)), Some(c));
            }
            e.undo();
            assert_eq!(e.colors(), &old);
            assert!(e.grid() == &grid);
            e.redo();
            assert!(e.colors().keys().all(|p| e.points().contains(p)));
        }
    }
    #[test]
    fn upper_edge_limits_and_top_turns() {
        let mut e = Editor::demo();
        e.draft = Grid::Tiers(
            3,
            vec![Tier {
                turn: 1,
                ..Tier::new(5, 0)
            }],
        );
        e.create();
        e.stroke([(2 * HALF, 0)], Some(3), None);
        assert!(e.grow_top());
        assert_eq!(e.colors().get(&(2 * HALF, 0)), Some(&3));
        for grid in [
            Grid::Loom(2, 300),
            Grid::Free(2, 300),
            Grid::uniform(3, 12, 3),
        ] {
            e.draft = grid;
            e.create();
            assert!(!e.grow_top());
        }
    }
    #[test]
    fn widening_a_single_tier_keeps_ink_and_strands_centered() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(3, 2, 3);
        e.create();
        e.stroke([(HALF, 0), (3 * HALF, 4)], Some(2), None);
        e.finish_stroke();
        assert!(e.add_strand((HALF, 8), 2, 3));
        let before = e.colors().clone();
        e.draft = Grid::Tiers(
            3,
            vec![
                Tier::new(5, 0),
                Tier {
                    pairs: 1,
                    ..Tier::new(5, 0)
                },
            ],
        );
        assert!(e.extend());
        assert_eq!(e.colors().len(), 4);
        for (&(x, y), c) in &before {
            assert_eq!(e.colors().get(&(x + 2 * HALF, y)), Some(c));
        }
        assert_eq!(e.strands().get(&(3 * HALF)), Some(&2));
        e.undo();
        assert_eq!(e.colors(), &before);
        e.redo();
        e.draft = Grid::uniform(3, 2, 3);
        assert!(e.crop());
        assert_eq!(e.colors(), &before);
    }
    #[test]
    fn widening_adds_whole_diamonds_and_preserves_the_shared_edge() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(1, 1, 3);
        e.create();
        e.stroke([(2 * HALF, 2)], Some(6), None);
        e.finish_stroke();
        e.draft = Grid::uniform(2, 1, 3);
        assert!(e.extend());
        assert_eq!(e.points().len(), 15);
        assert_eq!(e.colors().get(&(2 * HALF, 2)), Some(&6));
        e.undo();
        assert_eq!(e.points().len(), 8);
        e.redo();
        assert_eq!(e.points().len(), 15);
    }
    #[test]
    fn cropping_a_side_and_tier_moves_surviving_strands_without_mixing_ink() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(2, 2, 3);
        e.create();
        e.stroke([(HALF, 4), (HALF, 8), (3 * HALF, 4)], Some(7), None);
        e.finish_stroke();
        assert!(e.add_strand((HALF, 8), 6, 0));
        assert!(e.add_strand((3 * HALF, 8), 2, 2));
        e.stroke([(HALF, 9)], Some(3), None);
        e.stroke([(HALF, 10)], None, None);
        e.finish_stroke();
        let original = e.colors().clone();
        e.draft = Grid::uniform(1, 1, 3);
        assert_eq!(e.resize_preview().action, Action::Crop { lost: 4 });
        assert!(e.crop());
        assert_eq!(e.strands(), &BTreeMap::from([(HALF, 6)]));
        assert_eq!(e.colors().get(&(HALF, 5)), Some(&3));
        assert!(!e.colors().contains_key(&(HALF, 6)));
        assert_eq!(e.colors().get(&(HALF, 8)), Some(&0));
        assert_eq!(e.colors().get(&(HALF, 10)), Some(&0));
        assert_eq!(e.colors().len(), 6);
        assert!(e.colors().keys().all(|p| e.points().contains(p)));
        e.undo();
        assert_eq!(e.colors(), &original);
        assert_eq!(e.strands().len(), 2);
        e.redo();
        assert_eq!(e.colors().len(), 6);
    }
    #[test]
    fn extension_preserves_ink_and_has_its_own_undo_step() {
        let mut e = Editor::demo();
        let before = e.colors().clone();
        let initial = e.points().clone();
        if let Grid::Tiers(_, rows) = &mut e.draft {
            rows.push(Tier::new(9, 3));
        }
        assert!(e.extend());
        assert_eq!(e.colors(), &before);
        let p = (HALF, 25);
        assert!(e.points().contains(&p));
        e.stroke([p], Some(1), Some(p));
        e.finish_stroke();
        e.undo();
        assert!(e.points().contains(&p));
        assert_eq!(e.colors(), &before);
        e.undo();
        assert_eq!(e.points(), &initial);
        assert_eq!(e.colors(), &before);
        assert!(!e.previewing());
    }
    #[test]
    fn crop_preserves_intersection_and_undo_recovers_removed_beads() {
        for (from, to) in [
            (Grid::Loom(3, 2), Grid::Loom(2, 4)),
            (Grid::Free(3, 2), Grid::Free(2, 4)),
        ] {
            let mut e = Editor::demo();
            e.draft = from.clone();
            e.create();
            e.stroke([(0, 1), (2, 0), (2, 1)], Some(3), None);
            e.finish_stroke();
            e.draft = to.clone();
            assert_eq!(e.resize_preview().action, Action::Crop { lost: 2 });
            assert!(!e.extend());
            assert_eq!(e.colors().len(), 3);
            assert!(e.crop());
            assert_eq!(e.colors(), &BTreeMap::from([((0, 1), 3)]));
            assert_eq!(e.points().len(), 8);
            e.undo();
            assert!(e.grid() == &from && e.colors().len() == 3);
            e.redo();
            assert!(e.grid() == &to && e.colors().len() == 1);
        }
    }
    #[test]
    fn replacing_a_tier_is_not_a_safe_extension() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(9, 5, 5);
        assert!(!e.extend());
        assert!(e.previewing());
    }
}
