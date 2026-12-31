//! Visible horizontal rows in drawing order, independent of any thread route.
use crate::editor::Editor;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub color: Option<usize>,
    pub count: usize,
    pub columns: std::ops::RangeInclusive<i32>,
}
#[derive(Default, Clone, Copy)]
pub struct Order {
    pub reverse: bool,
    pub alternate: bool,
}
impl Order {
    pub fn right(self, index: usize) -> bool {
        self.reverse ^ (self.alternate && index % 2 == 1)
    }
}
#[derive(Default)]
pub struct Rows(Vec<Vec<Run>>);
impl Rows {
    pub fn new(editor: &Editor) -> Self {
        let mut rows = Self::default();
        // The point set sorts by column first, so each row receives increasing x.
        for &p in editor.points() {
            let Ok(y) = usize::try_from(p.1) else {
                continue;
            };
            if y >= rows.len() {
                rows.0.resize_with(y + 1, Vec::new);
            }
            let Some(runs) = rows.0.get_mut(y) else {
                continue;
            };
            let color = editor.colors().get(&p).copied();
            if let Some(last) = runs.last_mut()
                && last.color == color
            {
                last.count += 1;
                last.columns = *last.columns.start()..=p.0;
            } else {
                runs.push(Run {
                    color,
                    count: 1,
                    columns: p.0..=p.0,
                });
            }
        }
        rows
    }
    pub fn table(&self, order: Order) -> String {
        let mut text = String::from("Ряд\tНапрям\tГрупи");
        for index in 0..self.len() {
            let right = order.right(index);
            let direction = if right {
                "Справа наліво"
            } else {
                "Зліва направо"
            };
            let groups = self
                .at(index, right)
                .iter()
                .map(Run::label)
                .collect::<Vec<_>>()
                .join("  ");
            text.push_str(&format!("\n{}\t{direction}\t{groups}", index + 1));
        }
        text
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn at(&self, index: usize, reverse: bool) -> Vec<Run> {
        let mut result = self.0.get(index).cloned().unwrap_or_default();
        if reverse {
            result.reverse();
        }
        result
    }
}
impl Run {
    pub fn label(&self) -> String {
        let symbol = self.color.map_or('-', |i| char::from(b'A' + i as u8));
        format!("{symbol}{}", self.count)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{Grid, HALF};
    #[test]
    fn includes_blanks_and_reverses_runs_only() {
        let mut e = Editor::demo();
        e.draft = Grid::Loom(5, 2);
        e.create();
        e.stroke([(0, 0), (1, 0), (4, 0)], Some(2), None);
        let rows = Rows::new(&e);
        assert_eq!(rows.len(), 2);
        let pairs = |n, rev| {
            rows.at(n, rev)
                .into_iter()
                .map(|r| (r.color, r.count))
                .collect::<Vec<_>>()
        };
        assert_eq!(pairs(0, false), [(Some(2), 2), (None, 2), (Some(2), 1)]);
        assert_eq!(pairs(0, true), [(Some(2), 1), (None, 2), (Some(2), 2)]);
        assert_eq!(pairs(1, true), [(None, 5)]);
        assert!(pairs(2, true).is_empty());
    }
    #[test]
    fn counts_shared_tips_and_strands_once() {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(2, 1, 3);
        e.create();
        e.add_strand((HALF, 4), 3, 7);
        let rows = Rows::new(&e);
        assert_eq!(rows.len(), 8);
        let lengths: Vec<_> = (0..8)
            .map(|i| rows.at(i, false).iter().map(|r| r.count).sum::<usize>())
            .collect();
        assert_eq!(lengths, [2, 4, 3, 4, 2, 1, 1, 1]);
        assert_eq!(
            rows.at(6, false),
            [Run {
                color: Some(7),
                count: 1,
                columns: HALF..=HALF
            }]
        );
    }
}
