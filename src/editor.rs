//! The active drawing, the uncommitted construction and editing commands.
//! This module never depends on a window, renderer or file format.
use crate::completion;
use crate::pattern::{Grid, HALF, Ink, Point};
use std::collections::{BTreeMap, BTreeSet};

pub struct Editor {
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
                self.ink.stroke(p, color, width, self.mirror);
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

    pub fn create(&mut self) {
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
            hint.apply(&mut self.ink);
            self.anchor = hint.next;
            self.refresh();
        }
    }
    pub fn undo(&mut self) {
        self.clear_suggestions();
        self.ink.undo();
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
