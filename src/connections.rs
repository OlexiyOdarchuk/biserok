//! Local adjacency in the drawing. Thread technique can join separate regions.
use crate::{
    editor::Editor,
    pattern::{Grid, Point, bottom},
};
use std::collections::{BTreeMap, BTreeSet};

pub struct Connections(Option<BTreeMap<Point, Vec<Point>>>);
impl Connections {
    pub fn new(editor: &Editor) -> Self {
        if !matches!(editor.grid(), Grid::Tiers(..)) {
            return Self(None);
        }
        let mut edges = BTreeMap::<Point, Vec<Point>>::new();
        let mut link = |a, b| {
            edges.entry(a).or_default().push(b);
            edges.entry(b).or_default().push(a);
        };
        editor.grid().mesh_edges(&mut link);
        for (&x, &n) in editor.strands() {
            if let Some(end) = bottom(editor.points(), x) {
                for y in end - i32::from(n)..end {
                    link((x, y), (x, y + 1));
                }
            }
        }
        Self(Some(edges))
    }
    fn neighbors(&self, p @ (x, y): Point, mut visit: impl FnMut(Point)) {
        if let Some(edges) = &self.0 {
            if let Some(points) = edges.get(&p) {
                for &q in points {
                    visit(q);
                }
            }
        } else {
            for q in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                visit(q);
            }
        }
    }
    pub fn adjacent(&self, a: Point, b: Point) -> bool {
        let mut found = false;
        self.neighbors(a, |p| found |= p == b);
        found
    }
    pub fn visit(&self, start: Point, mut take: impl FnMut(Point) -> bool) {
        let mut pending = vec![start];
        while let Some(p) = pending.pop() {
            if take(p) {
                self.neighbors(p, |q| pending.push(q));
            }
        }
    }
    pub fn path(&self, e: &Editor, start: Point, end: Point) -> Option<Vec<Point>> {
        self.route(start, end, |p| e.colors().contains_key(&p))
    }
    pub fn draw_path(&self, e: &Editor, start: Point, end: Point) -> Option<Vec<Point>> {
        self.route(start, end, |p| e.points().contains(&p))
    }
    /// Minimize added beads first, then distance. The cost of entering a
    /// vertex is independent of its predecessor, so the first popped
    /// neighbor to discover it already offers the cheapest route.
    pub fn bridge(
        &self,
        e: &Editor,
        starts: impl IntoIterator<Item = Point>,
        target: impl Fn(Point) -> bool,
    ) -> Option<Vec<Point>> {
        use std::{
            cmp::Reverse,
            collections::{BinaryHeap, btree_map::Entry},
        };
        let mut pending = BinaryHeap::new();
        let mut previous = BTreeMap::new();
        for p in starts {
            if e.colors().contains_key(&p) && previous.insert(p, p).is_none() {
                pending.push(Reverse((0usize, 0usize, p)));
            }
        }
        while let Some(Reverse((gaps, steps, p))) = pending.pop() {
            if e.colors().contains_key(&p) && target(p) {
                let mut route = vec![p];
                let mut cursor = p;
                while let Some(&parent) = previous.get(&cursor) {
                    if parent == cursor {
                        break;
                    }
                    route.push(parent);
                    cursor = parent;
                }
                route.reverse();
                return Some(route);
            }
            self.neighbors(p, |q| {
                if e.points().contains(&q)
                    && let Entry::Vacant(entry) = previous.entry(q)
                {
                    entry.insert(p);
                    let extra = usize::from(!e.colors().contains_key(&q));
                    pending.push(Reverse((gaps + extra, steps + 1, q)));
                }
            });
        }
        None
    }
    fn route(&self, start: Point, end: Point, valid: impl Fn(Point) -> bool) -> Option<Vec<Point>> {
        use std::collections::{VecDeque, btree_map::Entry};
        if !valid(start) || !valid(end) {
            return None;
        }
        let mut pending = VecDeque::from([start]);
        let mut previous = BTreeMap::from([(start, start)]);
        while let Some(p) = pending.pop_front() {
            if p == end {
                let mut cursor = end;
                let mut result = vec![end];
                while cursor != start {
                    cursor = *previous.get(&cursor)?;
                    result.push(cursor);
                }
                result.reverse();
                return Some(result);
            }
            self.neighbors(p, |q| {
                if valid(q)
                    && let Entry::Vacant(entry) = previous.entry(q)
                {
                    entry.insert(p);
                    pending.push_back(q);
                }
            });
        }
        None
    }
}
pub fn groups(editor: &Editor) -> Vec<BTreeSet<Point>> {
    let graph = Connections::new(editor);
    let mut remaining: BTreeSet<_> = editor.colors().keys().copied().collect();
    let mut result = Vec::new();
    while let Some(&start) = remaining.first() {
        let mut group = BTreeSet::new();
        graph.visit(start, |p| remaining.remove(&p) && group.insert(p));
        result.push(group);
    }
    result.sort_by_key(BTreeSet::len);
    result
}

pub struct SingleGap {
    pub point: Point,
    pub groups: Vec<usize>,
}

/// Scan painted boundaries once. Multiple contacts with the same region
/// count once because all points of each group are visited together.
pub fn single_gaps(e: &Editor, groups: &[BTreeSet<Point>]) -> Vec<SingleGap> {
    if groups.len() < 2 {
        return Vec::new();
    }
    let graph = Connections::new(e);
    let mut contacts = BTreeMap::<Point, Vec<usize>>::new();
    for (id, group) in groups.iter().enumerate() {
        for &p in group {
            graph.neighbors(p, |q| {
                if e.points().contains(&q) && !e.colors().contains_key(&q) {
                    let ids = contacts.entry(q).or_default();
                    if ids.last() != Some(&id) {
                        ids.push(id);
                    }
                }
            });
        }
    }
    let mut gaps: Vec<_> = contacts
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(point, groups)| SingleGap { point, groups })
        .collect();
    gaps.sort_unstable_by_key(|g| (std::cmp::Reverse(g.groups.len()), g.point.1, g.point.0));
    gaps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::HALF;

    #[test]
    fn one_bead_can_merge_four_regions_but_a_hole_inside_one_is_ignored() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(3, 3);
        e.create();
        e.stroke([(0, 1), (1, 0), (2, 1), (1, 2)], Some(2), None);
        let options = single_gaps(&e, &groups(&e));
        assert_eq!(options.len(), 5);
        assert_eq!(
            options.first().map(|g| (g.point, g.groups.len())),
            Some(((1, 1), 4))
        );
        e.stroke([(0, 0), (0, 2), (2, 2)], Some(3), None);
        assert!(single_gaps(&e, &groups(&e)).is_empty());
    }

    #[test]
    fn shared_mesh_vertex_is_a_single_candidate() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(2, 1, 3);
        e.create();
        e.stroke([(3 * HALF / 2, 1), (5 * HALF / 2, 1)], Some(1), None);
        let options = single_gaps(&e, &groups(&e));
        assert_eq!(options.len(), 1);
        assert_eq!(options.first().map(|g| g.point), Some((2 * HALF, 2)));
    }

    #[test]
    fn bridge_prefers_one_gap_on_a_detour_to_three_on_the_direct_line() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(5, 2);
        e.create();
        e.stroke(
            [(0, 0), (0, 1), (1, 1), (3, 1), (4, 1), (4, 0)],
            Some(1),
            None,
        );
        let graph = Connections::new(&e);
        let route = graph.bridge(&e, [(0, 0)], |p| p == (4, 0));
        assert_eq!(
            route,
            Some(vec![(0, 0), (0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (4, 0)])
        );
        assert_eq!(graph.bridge(&e, [(2, 0)], |_| true), None);
        assert_eq!(graph.bridge(&e, [(0, 0)], |p| p == (5, 0)), None);
    }
    #[test]
    fn nearest_bridge_starts_at_the_boundary_and_uses_mesh_edges() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(2, 1, 3);
        e.create();
        let a = (3 * HALF / 2, 1);
        let b = (5 * HALF / 2, 1);
        e.stroke([(HALF, 0), a, b], Some(1), None);
        assert_eq!(
            Connections::new(&e).bridge(&e, [(HALF, 0), a], |p| p == b),
            Some(vec![a, (2 * HALF, 2), b])
        );
    }
    #[test]
    fn drawing_can_follow_unpainted_edges_and_strands_without_changing_inspection() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(1, 1, 3);
        e.create();
        e.add_strand((HALF, 4), 2, 3);
        let graph = Connections::new(&e);
        let a = (0, 2);
        let b = (HALF, 6);
        let path = vec![a, (HALF / 2, 3), (HALF, 4), (HALF, 5), b];
        assert_eq!(graph.draw_path(&e, a, b), Some(path.clone()));
        assert_eq!(
            graph.draw_path(&e, b, a),
            Some(path.into_iter().rev().collect())
        );
        assert_eq!(graph.draw_path(&e, a, (0, 0)), None);
        assert_eq!(graph.path(&e, a, b), None);
    }
    #[test]
    fn shortest_route_never_crosses_an_unpainted_gap() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(4, 3);
        e.create();
        let graph = Connections::new(&e);
        e.stroke(
            [(0, 0), (2, 0), (0, 1), (1, 1), (2, 1), (3, 2)],
            Some(1),
            None,
        );
        assert_eq!(
            graph.path(&e, (0, 0), (2, 0)),
            Some(vec![(0, 0), (0, 1), (1, 1), (2, 1), (2, 0)])
        );
        assert_eq!(graph.path(&e, (0, 0), (3, 2)), None);
        assert_eq!(graph.path(&e, (1, 0), (1, 0)), None);
        assert_eq!(graph.path(&e, (0, 0), (0, 0)), Some(vec![(0, 0)]));
        e.stroke([(1, 0)], Some(5), None);
        assert_eq!(
            graph.path(&e, (0, 0), (2, 0)),
            Some(vec![(0, 0), (1, 0), (2, 0)])
        );
    }
    #[test]
    fn shared_tips_join_different_colors_but_empty_beads_separate_them() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(2, 1, 3);
        e.create();
        e.stroke([(3 * HALF / 2, 1)], Some(2), None);
        e.stroke([(5 * HALF / 2, 1)], Some(7), None);
        assert_eq!(groups(&e).len(), 2);
        e.stroke([(2 * HALF, 2)], Some(1), None);
        assert_eq!(groups(&e).len(), 1);
        e.clear_colors();
        assert!(groups(&e).is_empty());
    }
}
