//! A motif consists of painted positions only. Placement is all-or-nothing.
use crate::{
    editor::Editor,
    pattern::{Grid, HALF, Point},
};
use std::collections::BTreeMap;
type Colors = BTreeMap<Point, usize>;

#[derive(Clone)]
pub struct Motif {
    source: Colors,
    offsets: Colors,
    mesh: bool,
    pub down: bool,
}
pub struct Fragment {
    pub remove: Colors,
    pub insert: Colors,
}

#[derive(Debug, PartialEq)]
pub enum Conflict {
    Grid,
    Outside,
    Occupied,
    Changed,
}
impl Motif {
    pub fn capture(e: &Editor, points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let source: Colors = points
            .into_iter()
            .filter_map(|p| Some((p, *e.colors().get(&p)?)))
            .collect();
        let mut motif = Self {
            offsets: source.clone(),
            source,
            down: false,
            mesh: matches!(e.grid(), Grid::Tiers(..)),
        };
        motif.normalize()?;
        Some(motif)
    }
    pub fn adapt_palette(
        &mut self,
        source: &crate::palette::Palette,
        target: &crate::palette::Palette,
    ) {
        let map = source.0.each_ref().map(|s| {
            target
                .0
                .iter()
                .enumerate()
                .min_by_key(|(_, other)| {
                    (
                        crate::palette::distance(s.rgb, other.rgb),
                        other.code != s.code,
                    )
                })
                .map(|(i, _)| i)
        });
        for c in self.source.values_mut().chain(self.offsets.values_mut()) {
            if let Some(original) = source.0.get(*c)
                && target.0.get(*c) != Some(original)
                && let Some(Some(index)) = map.get(*c)
            {
                *c = *index;
            }
        }
    }
    fn normalize(&mut self) -> Option<()> {
        let (&(x, y), _) = self.offsets.first_key_value()?;
        self.transform(|(a, b)| (a - x, b - y));
        Some(())
    }
    fn transform(&mut self, f: impl Fn(Point) -> Point) {
        self.offsets = self.offsets.iter().map(|(&p, &c)| (f(p), c)).collect();
    }
    pub fn toggled(&self, e: &Editor, points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let mut keys: std::collections::BTreeSet<_> = self.source.keys().copied().collect();
        for p in points {
            if !keys.remove(&p) {
                keys.insert(p);
            }
        }
        Self::capture(e, keys)
    }
    pub fn flip_vertical(&mut self) {
        self.transform(|(x, y)| (x, -y));
        self.normalize();
    }
    pub fn reflect(&mut self) {
        self.transform(|(x, y)| (-x, y));
        self.normalize();
    }
    pub fn rotate(&mut self) {
        if self.mesh {
            self.transform(|(x, y)| (-x, -y));
        } else {
            self.transform(|(x, y)| (-y, x));
        }
        self.normalize();
    }
    pub fn source(&self) -> &Colors {
        &self.source
    }
    pub fn cut(&self) -> Fragment {
        Fragment {
            remove: self.source.clone(),
            insert: Colors::new(),
        }
    }
    pub fn place(
        &self,
        e: &Editor,
        (x, y): Point,
        moving: bool,
        copies: u16,
    ) -> Result<Fragment, Conflict> {
        if self.mesh != matches!(e.grid(), Grid::Tiers(..)) || e.previewing() {
            return Err(Conflict::Grid);
        }
        if copies == 0 || usize::from(copies) * self.offsets.len() > e.points().len() {
            return Err(Conflict::Outside);
        }
        let mut edit = if moving {
            self.cut()
        } else {
            Fragment {
                remove: Colors::new(),
                insert: Colors::new(),
            }
        };
        if edit
            .remove
            .iter()
            .any(|(p, c)| e.colors().get(p) != Some(c))
        {
            return Err(Conflict::Changed);
        }
        let width = self
            .offsets
            .keys()
            .map(|p| p.0)
            .max()
            .ok_or(Conflict::Outside)?;
        let pitch = if self.mesh {
            (width / (2 * HALF) + 1) * 2 * HALF
        } else {
            width + 1
        };
        let mut anchor = (x, y);
        let mut ys = self.offsets.keys().map(|p| p.1);
        let initial = ys.next().ok_or(Conflict::Outside)?;
        let (min_y, max_y) = ys.fold((initial, initial), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let height = max_y - min_y + 1;
        for i in 0..copies {
            if i > 0 {
                if self.down {
                    // Skip gaps between actual positions on open mesh.
                    let start = anchor.1.checked_add(height).ok_or(Conflict::Outside)?;
                    anchor = *e
                        .points()
                        .range((x, start)..=(x, i32::MAX))
                        .next()
                        .ok_or(Conflict::Outside)?;
                } else {
                    anchor.0 = anchor.0.checked_add(pitch).ok_or(Conflict::Outside)?;
                }
            }
            for (&(a, b), &color) in &self.offsets {
                let p = (
                    anchor.0.checked_add(a).ok_or(Conflict::Outside)?,
                    anchor.1.checked_add(b).ok_or(Conflict::Outside)?,
                );
                if !e.points().contains(&p) {
                    return Err(Conflict::Outside);
                }
                if !edit.remove.contains_key(&p) && e.colors().get(&p).is_some_and(|v| *v != color)
                {
                    return Err(Conflict::Occupied);
                }
                edit.insert.insert(p, color);
            }
        }
        Ok(edit)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{Grid, HALF};
    fn loom() -> Editor {
        let mut e = Editor::demo();
        e.draft = Grid::Loom(6, 4);
        e.create();
        e.stroke([(0, 0)], Some(1), None);
        e.stroke([(1, 0)], Some(3), None);
        e.finish_stroke();
        e
    }
    #[test]
    fn extend_toggle_and_flip_selection() -> Result<(), Conflict> {
        let mut e = loom();
        e.stroke([(0, 1)], Some(4), None);
        let mut m = Motif::capture(&e, [(0, 0), (1, 0)]).ok_or(Conflict::Changed)?;
        m = m
            .toggled(&e, [(1, 0), (0, 1), (5, 3)])
            .ok_or(Conflict::Changed)?;
        assert_eq!(m.source().len(), 2);
        m.flip_vertical();
        let edit = m.place(&e, (4, 0), false, 1)?;
        assert_eq!(edit.insert.get(&(4, 0)), Some(&4));
        assert_eq!(edit.insert.get(&(4, 1)), Some(&1));
        assert!(m.toggled(&e, [(0, 0), (0, 1)]).is_none());
        Ok(())
    }
    #[test]
    fn down_uses_actual_rows_and_keeps_the_whole_command_atomic() -> Result<(), Conflict> {
        let e = loom();
        let mut m = Motif::capture(&e, [(0, 0), (1, 0)]).ok_or(Conflict::Outside)?;
        m.down = true;
        let plan = m.place(&e, (2, 1), false, 3)?;
        assert_eq!(plan.insert.len(), 6);
        assert_eq!(plan.insert.get(&(3, 3)), Some(&3));
        assert!(m.place(&e, (2, 1), false, 4).is_err());
        let mut e = Editor::demo();
        e.draft = Grid::uniform(1, 3, 3);
        e.create();
        e.stroke([(HALF, 0)], Some(2), None);
        e.finish_stroke();
        let mut m = Motif::capture(&e, [(HALF, 0)]).ok_or(Conflict::Outside)?;
        m.down = true;
        let plan = m.place(&e, (HALF, 4), false, 3)?;
        assert_eq!(
            plan.insert,
            Colors::from([((HALF, 4), 2), ((HALF, 8), 2), ((HALF, 12), 2)])
        );
        Ok(())
    }
    #[test]
    fn overlap_moves_in_one_step() -> Result<(), Conflict> {
        let mut e = loom();
        let before = e.colors().clone();
        let motif = Motif::capture(&e, [(0, 0), (1, 0)]).ok_or(Conflict::Outside)?;
        let edit = motif.place(&e, (1, 0), true, 1)?;
        assert!(e.apply_fragment(&edit));
        assert_eq!(e.colors(), &Colors::from([((1, 0), 1), ((2, 0), 3)]));
        e.undo();
        assert_eq!(e.colors(), &before);
        e.redo();
        assert!(!e.colors().contains_key(&(0, 0)));
        Ok(())
    }
    #[test]
    fn paste_rejects_partial_or_occupied_copies() -> Result<(), Conflict> {
        let mut e = loom();
        let mut m = Motif::capture(&e, [(0, 0), (1, 0)]).ok_or(Conflict::Outside)?;
        assert!(m.place(&e, (1, 0), false, 1).is_err());
        assert!(m.place(&e, (3, 1), false, 2).is_err());
        m.reflect();
        let edit = m.place(&e, (2, 2), false, 2)?;
        assert!(e.apply_fragment(&edit));
        assert_eq!(e.colors().get(&(2, 2)), Some(&3));
        assert_eq!(e.colors().get(&(5, 2)), Some(&1));
        assert_eq!(e.colors().len(), 6);
        e.undo();
        assert_eq!(e.colors().len(), 2);
        m.rotate();
        assert!(e.apply_fragment(&m.place(&e, (2, 0), false, 1)?));
        assert_eq!(e.colors().get(&(2, 1)), Some(&1));
        Ok(())
    }
    #[test]
    fn mesh_must_align_with_real_beads() -> Result<(), Conflict> {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(3, 1, 3);
        e.create();
        e.stroke([(0, 2), (HALF / 2, 1)], Some(3), None);
        e.finish_stroke();
        let m = Motif::capture(&e, [(0, 2), (HALF / 2, 1)]).ok_or(Conflict::Outside)?;
        assert!(m.place(&e, (2 * HALF, 2), false, 1).is_ok());
        assert!(m.place(&e, (HALF, 0), false, 1).is_err());
        Ok(())
    }
}
