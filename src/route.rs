//! A reversible walk on the painted graph, independent of document history.
use crate::{connections::Connections, editor::Editor, pattern::Point};
use std::collections::BTreeMap;

#[derive(Default, Debug, PartialEq, Eq)]
pub enum Hint {
    #[default]
    None,
    Empty,
    Same,
    Disconnected,
}
pub struct Route {
    graph: Connections,
    cursor: Option<usize>,
    passes: Vec<usize>,
    pub steps: Vec<Point>,
    pub proposal: Vec<Point>,
    pub hint: Hint,
    visits: BTreeMap<Point, usize>,
    actions: Vec<usize>,
    future: Vec<Vec<Point>>,
}
impl Route {
    pub fn new(e: &Editor) -> Self {
        Self {
            graph: Connections::new(e),
            cursor: None,
            passes: vec![],
            steps: vec![],
            proposal: vec![],
            hint: Hint::None,
            visits: BTreeMap::new(),
            actions: vec![],
            future: vec![],
        }
    }
    pub fn current(&self) -> Option<(usize, Point, usize)> {
        let i = self.cursor?;
        Some((i, *self.steps.get(i)?, *self.passes.get(i)?))
    }
    pub fn seek(&mut self, index: usize) {
        if self.proposal.is_empty() {
            self.cursor = self.steps.len().checked_sub(1).map(|last| index.min(last));
        }
    }
    pub fn edit(&mut self) {
        self.cursor = None;
    }
    pub fn segments(&self) -> Vec<&[Point]> {
        self.actions
            .iter()
            .enumerate()
            .filter_map(|(i, &start)| {
                let end = self.actions.get(i + 1).copied().unwrap_or(self.steps.len());
                self.steps.get(start..end)
            })
            .collect()
    }
    pub fn restore(e: &Editor, segments: Vec<Vec<Point>>) -> Option<Self> {
        let mut route = Self::new(e);
        let mut previous = None;
        for segment in segments {
            if segment.is_empty() || (previous.is_none() && segment.len() != 1) {
                return None;
            }
            for &p in &segment {
                if !e.colors().contains_key(&p)
                    || previous.is_some_and(|q| !route.graph.adjacent(q, p))
                {
                    return None;
                }
                previous = Some(p);
            }
            route.append(&segment);
        }
        previous.map(|_| route)
    }
    pub fn revisited(&self) -> impl Iterator<Item = (&Point, &usize)> {
        self.visits.iter().filter(|(_, n)| **n > 1)
    }
    pub fn repeats(&self) -> usize {
        self.steps.len() - self.visits.len()
    }
    pub fn count(&self, p: &Point) -> usize {
        self.visits.get(p).copied().unwrap_or_default()
    }
    pub fn pick(&mut self, e: &Editor, p: Point) {
        if self.cursor.is_some() {
            return;
        }
        self.dismiss();
        if !e.colors().contains_key(&p) {
            self.hint = Hint::Empty;
            return;
        }
        if let Some(&start) = self.steps.last() {
            if start == p {
                self.hint = Hint::Same;
                return;
            }
            let Some(path) = self.graph.path(e, start, p) else {
                self.hint = Hint::Disconnected;
                return;
            };
            if path.len() > 2 {
                self.proposal = path.into_iter().skip(1).collect();
                return;
            }
        }
        self.future.clear();
        self.append(&[p]);
    }
    pub fn dismiss(&mut self) {
        self.hint = Hint::None;
        self.proposal.clear();
    }
    pub fn accept(&mut self) {
        if self.proposal.is_empty() {
            return;
        }
        let next = std::mem::take(&mut self.proposal);
        self.future.clear();
        self.append(&next);
    }
    fn append(&mut self, points: &[Point]) {
        self.actions.push(self.steps.len());
        for &p in points {
            let count = self.visits.entry(p).or_default();
            *count += 1;
            self.passes.push(*count);
            self.steps.push(p);
        }
    }
    pub fn history(&self) -> (bool, bool) {
        if self.cursor.is_some() {
            return (false, false);
        }
        (
            !self.proposal.is_empty() || !self.actions.is_empty(),
            !self.future.is_empty(),
        )
    }
    pub fn undo(&mut self) {
        if self.cursor.is_some() {
            return;
        }
        let pending = !self.proposal.is_empty();
        self.dismiss();
        if pending {
            return;
        }
        if let Some(start) = self.actions.pop() {
            self.passes.truncate(start);
            let removed = self.steps.split_off(start);
            for p in &removed {
                if let Some(n) = self.visits.get_mut(p) {
                    *n -= 1;
                    if *n == 0 {
                        self.visits.remove(p);
                    }
                }
            }
            self.future.push(removed);
        }
    }
    pub fn redo(&mut self) {
        if self.cursor.is_some() {
            return;
        }
        if let Some(points) = self.future.pop() {
            self.dismiss();
            self.append(&points);
        }
    }
    pub fn table(&self, e: &Editor) -> String {
        let mut rows = BTreeMap::<i32, usize>::new();
        let mut positions = BTreeMap::new();
        for &p in e.points() {
            let col = rows.entry(p.1).or_default();
            *col += 1;
            if self.visits.contains_key(&p) {
                positions.insert(p, *col);
            }
        }
        let mut text = String::from("Крок\tРяд\tМісце зліва\tКолір\tПрохід");
        for (index, (&p, pass)) in self.steps.iter().zip(&self.passes).enumerate() {
            if let (Some(col), Some(&color)) = (positions.get(&p), e.colors().get(&p)) {
                text.push_str(&format!(
                    "\n{}\t{}\t{col}\t{}\t{pass}",
                    index + 1,
                    p.1 + 1,
                    char::from(b'A' + color as u8)
                ));
            }
        }
        text
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{Grid, HALF};

    #[test]
    fn weaving_is_read_only_and_counts_passes_at_the_current_step() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(2, 1);
        e.create();
        e.stroke([(0, 0), (1, 0)], Some(3), None);
        let mut r = Route::new(&e);
        r.seek(0);
        assert_eq!(r.current(), None);
        r.pick(&e, (0, 0));
        r.pick(&e, (1, 0));
        r.pick(&e, (0, 0));
        r.seek(0);
        assert_eq!(r.current(), Some((0, (0, 0), 1)));
        r.pick(&e, (1, 0));
        r.undo();
        assert_eq!(r.history(), (false, false));
        assert_eq!(r.steps.len(), 3);
        r.seek(usize::MAX);
        assert_eq!(r.current(), Some((2, (0, 0), 2)));
        r.edit();
        r.undo();
        assert_eq!(r.steps.len(), 2);
        r.redo();
        r.seek(2);
        assert_eq!(r.current(), Some((2, (0, 0), 2)));
    }
    #[test]
    fn jumps_require_confirmation_and_backtracking_counts_repeated_passes() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(5, 1);
        e.create();
        e.stroke([(0, 0), (1, 0), (2, 0), (4, 0)], Some(1), None);
        e.finish_stroke();
        let mut r = Route::new(&e);
        r.pick(&e, (3, 0));
        assert_eq!(r.hint, Hint::Empty);
        r.pick(&e, (0, 0));
        r.pick(&e, (0, 0));
        assert_eq!(r.hint, Hint::Same);
        r.pick(&e, (4, 0));
        assert_eq!(r.hint, Hint::Disconnected);
        r.pick(&e, (2, 0));
        assert_eq!(r.steps, [(0, 0)]);
        assert_eq!(r.proposal, [(1, 0), (2, 0)]);
        r.accept();
        r.pick(&e, (1, 0));
        assert_eq!(r.repeats(), 1);
        assert_eq!(
            r.table(&e),
            "Крок\tРяд\tМісце зліва\tКолір\tПрохід\n1\t1\t1\tB\t1\n2\t1\t2\tB\t1\n3\t1\t3\tB\t1\n4\t1\t2\tB\t2"
        );
        r.undo();
        assert_eq!(r.repeats(), 0);
        r.undo();
        assert_eq!(r.steps, [(0, 0)]);
        r.redo();
        assert_eq!(r.steps, [(0, 0), (1, 0), (2, 0)]);
        r.pick(&e, (1, 0));
        assert_eq!(r.history(), (true, false));
    }

    #[test]
    fn mesh_and_strand_share_the_same_route_and_use_visible_positions() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(1, 1, 3);
        e.create();
        e.stroke([(HALF / 2, 3), (HALF, 4)], Some(2), None);
        e.finish_stroke();
        e.add_strand((HALF, 4), 2, 3);
        let mut r = Route::new(&e);
        r.pick(&e, (HALF / 2, 3));
        r.pick(&e, (HALF, 6));
        assert_eq!(r.proposal, [(HALF, 4), (HALF, 5), (HALF, 6)]);
        r.undo();
        assert!(r.proposal.is_empty());
        assert_eq!(r.steps, [(HALF / 2, 3)]);
        assert!(r.table(&e).ends_with("1\t4\t1\tC\t1"));
        r.undo();
        assert!(r.steps.is_empty());
    }
}
