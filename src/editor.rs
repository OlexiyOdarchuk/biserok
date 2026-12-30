//! The active drawing, the uncommitted construction and editing commands.
//! This module never depends on a window, renderer or file format.
use crate::completion;
use crate::pattern::{Grid, HALF, Ink, Point};
use std::collections::{BTreeMap, BTreeSet};

pub struct Editor {
    pub revision: u64,
    grid: Grid,
    pub draft: Grid,
    points: BTreeSet<Point>,
    ink: Ink,
    pub mirror: bool,
    pub assist: bool,
    hints: Vec<completion::Hint>,
    anchor: Option<Point>,
    pending: Option<Point>,
}

impl Editor {
    pub fn demo() -> Self {
        let grid = Grid::uniform(9, 4, 4);
        let points = grid.points();
        let mut ink = Ink::default();
        for &(x, y) in &points {
            let column = x * 3 / HALF;
            if column > 33 {
                continue;
            }
            let d = ((column - 3).rem_euclid(12) - 6).abs() + (y - 12).abs();
            let c = match d {
                0..=3 => 0,
                4..=6 => 1,
                7..=9 => 6,
                _ if y == 0 || y == 24 => 2,
                _ => 7,
            };
            ink.colors.insert((x, y), c);
        }
        let anchor = (11 * HALF, 12);
        let hints = completion::suggest(&points, &ink.colors, grid.bounds().0, anchor);
        Self {
            revision: 0,
            assist: true,
            anchor: Some(anchor),
            hints,
            pending: None,

            draft: grid.clone(),
            grid,
            points,
            ink,
            mirror: false,
        }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }
    pub fn from_drawing(
        grid: Grid,
        points: BTreeSet<Point>,
        colors: BTreeMap<Point, usize>,
    ) -> Self {
        let mut ink = Ink::default();
        ink.colors = colors;
        Self {
            revision: 0,
            grid: grid.clone(),
            draft: grid,
            points,
            ink,
            mirror: false,
            assist: true,
            hints: vec![],
            anchor: None,
            pending: None,
        }
    }
    pub fn points(&self) -> &BTreeSet<Point> {
        &self.points
    }
    pub fn colors(&self) -> &BTreeMap<Point, usize> {
        &self.ink.colors
    }
    pub fn previewing(&self) -> bool {
        self.grid != self.draft
    }
    pub fn cancel_preview(&mut self) {
        self.draft.clone_from(&self.grid);
    }
    pub fn hints(&self) -> &[completion::Hint] {
        &self.hints
    }
    pub fn dismiss(&mut self) {
        self.hints.clear();
    }
    pub fn cycle_hint(&mut self) {
        if self.hints.len() > 1 {
            self.hints.rotate_left(1);
        }
    }

    pub fn stroke(
        &mut self,
        hits: impl IntoIterator<Item = Point>,
        color: Option<usize>,
        nearest: Option<Point>,
    ) {
        if self.previewing() {
            return;
        }
        self.dismiss();
        let width = self.grid.bounds().0;
        for p in hits {
            if self.points.contains(&p) {
                if self.ink.stroke(p, color, width, self.mirror) {
                    self.revision += 1;
                }
                if nearest == Some(p) && color.is_some() {
                    self.pending = Some(p);
                }
            }
        }
        if color.is_none() {
            self.anchor = None;
            self.pending = None;
        }
    }

    pub fn apply_fragment(&mut self, edit: &crate::motif::Fragment) -> bool {
        if self.previewing()
            || edit
                .remove
                .iter()
                .any(|(p, c)| self.colors().get(p) != Some(c))
            || edit.insert.iter().any(|(p, c)| {
                !self.points.contains(p)
                    || (!edit.remove.contains_key(p)
                        && self.colors().get(p).is_some_and(|old| old != c))
            })
        {
            return false;
        }
        self.clear_suggestions();
        self.ink.finish();
        let mut changed = false;
        for &p in edit.remove.keys().filter(|p| !edit.insert.contains_key(p)) {
            changed |= self.ink.paint(p, None);
        }
        for (&p, &c) in &edit.insert {
            changed |= self.ink.paint(p, Some(c));
        }
        self.ink.finish();
        if changed {
            self.revision += 1;
        }
        changed
    }

    pub fn can_extend(&self) -> bool {
        if let (Grid::Loom(w, h), Grid::Loom(x, y)) = (&self.grid, &self.draft) {
            return x >= w && y >= h && (x > w || y > h) && *x <= 300 && *y <= 300;
        }
        matches!((&self.grid,&self.draft),(Grid::Tiers(w,a),Grid::Tiers(v,b)) if w==v && b.len()>a.len() && b.starts_with(a))
    }

    pub fn extend(&mut self) -> bool {
        if !self.can_extend() {
            return false;
        }
        let points = self.draft.points();
        if points.is_empty() {
            return false;
        }
        self.ink.record_extension(self.grid.clone());
        self.revision += 1;
        self.grid.clone_from(&self.draft);
        self.points = points;
        self.clear_suggestions();
        true
    }

    pub fn create(&mut self) {
        self.revision += 1;
        self.grid.clone_from(&self.draft);
        self.points = self.grid.points();
        self.clear_suggestions();
        self.ink = Ink::default();
    }
    pub fn finish_stroke(&mut self) -> bool {
        self.ink.finish();
        if let Some(p) = self.pending.take() {
            self.anchor = Some(p);
            self.refresh();
            return true;
        }
        false
    }
    pub fn refresh(&mut self) {
        self.hints.clear();
        if self.assist
            && self.grid == self.draft
            && let Some(p) = self.anchor
        {
            self.hints =
                completion::suggest(&self.points, &self.ink.colors, self.grid.bounds().0, p);
        }
    }
    pub fn accept(&mut self) {
        if !self.previewing()
            && let Some(hint) = self.hints.first()
        {
            self.revision += 1;
            hint.apply(&mut self.ink);
            self.anchor = hint.next;
            self.refresh();
        }
    }
    pub fn undo(&mut self) {
        self.navigate_history(Ink::undo);
    }
    pub fn redo(&mut self) {
        self.navigate_history(Ink::redo);
    }
    fn navigate_history(&mut self, step: fn(&mut Ink, &mut Grid) -> bool) {
        self.clear_suggestions();
        let old = self.grid.clone();
        if step(&mut self.ink, &mut self.grid) {
            self.revision += 1;
            if self.grid != old {
                self.cancel_preview();
                self.points = self.grid.points();
            }
        }
    }
    fn clear_suggestions(&mut self) {
        self.anchor = None;
        self.hints.clear();
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_color_keeps_saved_revision() {
        let mut e = Editor::demo();
        let rev = e.revision;
        let c = e.colors().get(&(0, 3)).copied();
        e.stroke([(0, 3)], c, None);
        e.finish_stroke();
        assert_eq!(e.revision, rev);
    }
    #[test]
    fn loom_history_preserves_order_and_branches() {
        let mut e = Editor::demo();
        e.draft = Grid::Loom(2, 3);
        e.create();
        e.stroke([(1, 2)], Some(4), None);
        e.finish_stroke();
        e.draft = Grid::Loom(1, 4);
        assert!(!e.extend());
        e.draft = Grid::Loom(3, 4);
        assert!(e.extend());
        e.stroke([(2, 3)], Some(2), None);
        e.finish_stroke();
        e.undo();
        e.undo();
        assert_eq!(e.points().len(), 6);
        assert_eq!(e.colors().get(&(1, 2)), Some(&4));
        e.redo();
        e.redo();
        assert_eq!(e.points().len(), 12);
        assert_eq!(e.colors().get(&(2, 3)), Some(&2));
        e.undo();
        e.stroke([(0, 0)], Some(3), None);
        e.finish_stroke();
        e.redo();
        assert!(!e.colors().contains_key(&(2, 3)));
        e.draft = Grid::Loom(301, 4);
        assert!(!e.extend());
    }
    #[test]
    fn accepted_hint_redoes_as_one_action() {
        let mut e = Editor::demo();
        e.accept();
        let after = e.colors().clone();
        e.undo();
        assert_ne!(e.colors(), &after);
        e.redo();
        assert_eq!(e.colors(), &after);
    }
    #[test]
    fn changing_the_draft_cannot_modify_the_drawing() {
        let mut e = Editor::demo();
        let before = e.colors().clone();
        e.draft = Grid::Loom(8, 3);
        e.accept();
        e.stroke([(0, 3)], None, None);
        assert_eq!(e.colors(), &before);
        e.create();
        assert_eq!(e.points().len(), 24);
        assert!(e.colors().is_empty());
        e.undo();
        assert!(e.colors().is_empty());
    }

    #[test]
    fn brush_ignores_invalid_beads_and_undo_restores_both_sides() {
        let mut e = Editor::demo();
        e.draft = Grid::Loom(7, 1);
        e.create();
        e.mirror = true;
        e.stroke([(-1, 0), (1, 0), (3, 0), (7, 0)], Some(2), Some((3, 0)));
        e.finish_stroke();
        assert_eq!(e.colors().len(), 3);
        assert!(e.colors().keys().all(|p| e.points().contains(p)));
        e.undo();
        assert!(e.colors().is_empty());
    }
}

#[cfg(test)]
mod extension_tests {
    use super::*;
    use crate::pattern::Tier;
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
    fn replacing_a_tier_is_not_a_safe_extension() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(9, 5, 5);
        assert!(!e.extend());
        assert!(e.previewing());
    }
}
