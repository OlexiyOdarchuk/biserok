//! The active drawing, the uncommitted construction and editing commands.
//! This module never depends on a window, renderer or file format.
use crate::completion;
use crate::pattern::{Grid, HALF, Ink, Point, Strands, attach, bottom};
use std::collections::{BTreeMap, BTreeSet};

type Drawing = (BTreeSet<Point>, BTreeMap<Point, usize>);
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
        strands: Strands,
        palette: crate::palette::Palette,
    ) -> Self {
        let mut ink = Ink::default();
        ink.palette = palette;
        ink.colors = colors;
        ink.strands = strands;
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
                let paired = self.mirror && self.points.contains(&(width - p.0, p.1));
                if self.ink.stroke(p, color, width, paired) {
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

    pub fn strands(&self) -> &Strands {
        &self.ink.strands
    }
    pub fn palette(&self) -> &crate::palette::Palette {
        &self.ink.palette
    }
    pub fn set_swatch(&mut self, i: usize, swatch: crate::palette::Swatch) -> bool {
        if self.previewing() || !self.ink.set_swatch(i, swatch) {
            return false;
        }
        self.revision += 1;
        true
    }
    pub fn replace_color(&mut self, from: usize, to: usize) -> bool {
        if from == to || self.palette().0.get(to).is_none() {
            return false;
        }
        let remove: BTreeMap<_, _> = self
            .colors()
            .iter()
            .filter(|&(_, c)| *c == from)
            .map(|(&p, &c)| (p, c))
            .collect();
        if remove.is_empty() {
            return false;
        }
        let insert = remove.keys().map(|&p| (p, to)).collect();
        self.apply_fragment(&crate::motif::Fragment { remove, insert })
    }
    pub fn clear_colors(&mut self) {
        let painted: Vec<_> = self.colors().keys().copied().collect();
        if painted.is_empty() || self.previewing() {
            return;
        }
        self.ink.finish();
        for p in painted {
            self.ink.paint(p, None);
        }
        self.ink.finish();
        self.revision += 1;
        self.clear_suggestions();
    }
    pub fn strand_end(&self, p: Point) -> bool {
        !self.previewing()
            && matches!(self.grid, Grid::Tiers(..))
            && bottom(&self.points, p.0) == Some(p.1)
    }
    pub fn add_strand(&mut self, p: Point, count: u16, color: usize) -> bool {
        if !self.strand_end(p) || count == 0 || count > 100 {
            return false;
        }
        let mut strands = self.ink.strands.clone();
        let len = strands.entry(p.0).or_default();
        if *len + count > 100 {
            return false;
        }
        *len += count;
        self.ink.finish();
        for n in 1..=i32::from(count) {
            let pos = (p.0, p.1 + n);
            self.points.insert(pos);
            self.ink.paint(pos, Some(color));
        }
        self.finish_strand(strands);
        true
    }
    pub fn remove_strand(&mut self, p: Point) -> bool {
        if !self.strand_end(p) {
            return false;
        }
        let mut strands = self.ink.strands.clone();
        let Some(len) = strands.get_mut(&p.0) else {
            return false;
        };
        *len -= 1;
        if *len == 0 {
            strands.remove(&p.0);
        }
        self.ink.finish();
        self.ink.paint(p, None);
        self.points.remove(&p);
        self.finish_strand(strands);
        true
    }
    fn finish_strand(&mut self, strands: Strands) {
        self.ink.finish_shape(self.grid.clone(), strands);
        self.revision += 1;
        self.clear_suggestions();
    }
    pub fn crop_loss(&self) -> Option<usize> {
        let ((w, h), (x, y)) = match (&self.grid, &self.draft) {
            (Grid::Loom(w, h), Grid::Loom(x, y)) | (Grid::Free(w, h), Grid::Free(x, y)) => {
                ((*w, *h), (*x, *y))
            }
            _ => return None,
        };
        if !(1..=300).contains(&x) || !(1..=300).contains(&y) || (x >= w && y >= h) {
            return None;
        }
        Some(
            self.colors()
                .keys()
                .filter(|&&(i, j)| i >= x || j >= y)
                .count(),
        )
    }
    pub fn extension_preview(&self) -> Option<Drawing> {
        if !self.can_extend() && self.crop_loss().is_none() {
            return None;
        }
        let mut points = self.draft.points();
        if points.is_empty() || !attach(&mut points, self.strands()) {
            return None;
        }
        let mut colors = self.colors().clone();
        for (&x, &n) in self.strands() {
            let old = bottom(&self.points, x)?;
            let new = bottom(&points, x)?;
            for i in 0..i32::from(n) {
                if let Some(c) = colors.remove(&(x, old - i)) {
                    colors.insert((x, new - i), c);
                }
            }
        }
        colors.retain(|p, _| points.contains(p));
        Some((points, colors))
    }
    pub fn can_extend(&self) -> bool {
        if let (Grid::Loom(w, h), Grid::Loom(x, y)) | (Grid::Free(w, h), Grid::Free(x, y)) =
            (&self.grid, &self.draft)
        {
            return x >= w && y >= h && (x > w || y > h) && *x <= 300 && *y <= 300;
        }
        let (Grid::Tiers(w, a), Grid::Tiers(v, b)) = (&self.grid, &self.draft) else {
            return false;
        };
        w == v
            && a != b
            && b.len() >= a.len()
            && a.iter().zip(b).all(|(old, new)| {
                old == new || (old.turn == 0 && old.bridge == new.bridge && old.size == new.size)
            })
    }

    pub fn extend(&mut self) -> bool {
        self.can_extend() && self.resize()
    }
    pub fn crop(&mut self) -> bool {
        self.crop_loss().is_some() && self.resize()
    }
    fn resize(&mut self) -> bool {
        let Some((points, colors)) = self.extension_preview() else {
            return false;
        };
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
        self.ink
            .finish_shape(self.grid.clone(), self.ink.strands.clone());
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
        let strands = self.ink.strands.clone();
        if step(&mut self.ink, &mut self.grid) {
            self.revision += 1;
            if self.grid != old || self.ink.strands != strands {
                self.cancel_preview();
                self.points = self.grid.points();
                attach(&mut self.points, &self.ink.strands);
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
    fn manual_strands_follow_the_bottom_edge_and_undo() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(2, 1, 3);
        e.create();
        let before = e.points().len();
        assert!(!e.add_strand((HALF, 0), 2, 1));
        assert!(!e.add_strand((HALF, 4), 101, 1));
        assert!(e.add_strand((HALF, 4), 3, 15));
        assert!(e.add_strand((3 * HALF, 4), 1, 9));
        assert_eq!(e.points().len(), before + 4);
        assert_eq!(e.colors().get(&(HALF, 7)), Some(&15));
        e.draft = Grid::uniform(2, 2, 3);
        assert!(e.extend());
        assert_eq!(e.colors().get(&(HALF, 11)), Some(&15));
        assert_eq!(e.colors().get(&(3 * HALF, 9)), Some(&9));
        assert_eq!(e.colors().len(), 4);
        e.undo();
        assert_eq!(e.colors().get(&(HALF, 7)), Some(&15));
        e.undo();
        assert_eq!(e.points().len(), before + 3);
        e.redo();
        e.redo();
        assert_eq!(e.colors().get(&(HALF, 11)), Some(&15));
        assert!(e.remove_strand((HALF, 11)));
        assert!(!e.points().contains(&(HALF, 11)));
        e.undo();
        assert_eq!(e.colors().get(&(HALF, 11)), Some(&15));
    }
    #[test]
    fn clear_does_not_forget_the_shape() {
        let mut e = Editor::demo();
        let original = e.colors().clone();
        e.clear_colors();
        assert!(e.colors().is_empty());
        assert_eq!(e.points().len(), 373);
        e.undo();
        assert_eq!(e.colors(), &original);
    }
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
            assert_eq!(e.crop_loss(), Some(2));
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
