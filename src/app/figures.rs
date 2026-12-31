//! A two-click drawing gesture. Keep the preview separate from document history.
use crate::{
    brush::Figure,
    connections::Connections,
    editor::Editor,
    pattern::{Grid, Point},
};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Figures {
    pub kind: Figure,
    pub solid: bool,
    start: Option<(Point, u64)>,
    preview: Option<(Point, Vec<Point>)>,
}

impl Figures {
    pub fn anchor(&self) -> Option<Point> {
        self.start.map(|(p, _)| p)
    }
    pub fn cancel(&mut self) {
        self.start = None;
        self.preview = None;
    }
    pub fn bar(&mut self, ui: &mut Ui, editor: &Editor) {
        use Figure::*;
        if self
            .start
            .is_some_and(|(_, revision)| revision != editor.revision)
        {
            self.cancel();
        }
        ui.horizontal_wrapped(|ui| {
            if matches!(editor.grid(), Grid::Tiers(..)) {
                ui.small("Лінія вздовж сітки");
            } else {
                let before = (self.kind, self.solid);
                for (kind, name) in [
                    (Line, "Лінія"),
                    (Rectangle, "Рамка"),
                    (Diamond, "Ромб"),
                    (Oval, "Овал"),
                ] {
                    ui.selectable_value(&mut self.kind, kind, name);
                }
                if self.kind != Line {
                    ui.checkbox(&mut self.solid, "Заповнити");
                }
                if (self.kind, self.solid) != before {
                    self.preview = None;
                }
            }
            ui.small(if self.start.is_some() {
                "Кінець · Esc скасовує"
            } else {
                "Клацніть початкову точку"
            });
        });
    }
    pub fn preview(&mut self, editor: &Editor, target: Point) -> &[Point] {
        if self.preview.as_ref().is_none_or(|(p, _)| *p != target) {
            let path = match self.start {
                None => vec![target],
                Some((start, _)) if matches!(editor.grid(), Grid::Tiers(..)) => {
                    Connections::new(editor)
                        .draw_path(editor, start, target)
                        .unwrap_or_default()
                }
                Some((start, _)) => self.kind.cells(start, target, self.solid),
            };
            self.preview = Some((target, path));
        }
        self.preview
            .as_ref()
            .map_or(&[], |(_, path)| path.as_slice())
    }
    pub fn click(&mut self, editor: &Editor, p: Point) -> Vec<Point> {
        if self.start.is_none() {
            self.start = Some((p, editor.revision));
            self.preview = None;
            return Vec::new();
        }
        self.preview(editor, p);
        let path = self
            .preview
            .take()
            .map(|(_, path)| path)
            .unwrap_or_default();
        if !path.is_empty() {
            self.cancel();
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_and_cancel_leave_no_ink_and_commit_undoes_as_one() {
        let mut editor = Editor::demo();
        editor.draft = Grid::Free(5, 5);
        editor.create();
        let mut gesture = Figures {
            kind: Figure::Diamond,
            ..Default::default()
        };
        assert!(gesture.click(&editor, (0, 0)).is_empty());
        let preview = gesture.preview(&editor, (4, 4)).to_vec();
        assert_eq!(preview.len(), 8);
        gesture.cancel();
        assert!(editor.colors().is_empty());
        assert!(gesture.click(&editor, (4, 4)).is_empty());
        let points = gesture.click(&editor, (0, 0));
        assert_eq!(points, preview);
        editor.stroke(points, Some(3), None);
        editor.finish_stroke();
        assert_eq!(editor.colors().len(), 8);
        editor.undo();
        assert!(editor.colors().is_empty());
    }
}
