//! Inspect painted components without changing the active project.
use super::{Studio, theme};
use crate::{
    connections::{self, Connections},
    editor::Editor,
    pattern::Point,
};
use eframe::egui::*;
use std::collections::BTreeSet;

#[derive(Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Scheme,
    Materials,
    Links,
}

pub(super) struct Report {
    revision: u64,
    groups: Vec<BTreeSet<Point>>,
    selected: usize,
    start: Option<Point>,
    end: Option<Point>,
    path: Vec<Point>,
}
impl Report {
    fn new(e: &Editor) -> Self {
        Self {
            revision: e.revision,
            groups: connections::groups(e),
            selected: 0,
            start: None,
            end: None,
            path: vec![],
        }
    }
    pub(super) fn click(&mut self, e: &Editor, p: Point) {
        if !e.colors().contains_key(&p) {
            return;
        }
        if let Some(start) = self.start
            && self.end.is_none()
        {
            self.end = Some(p);
            self.path = Connections::new(e).path(e, start, p).unwrap_or_default();
        } else {
            self.start = Some(p);
            self.end = None;
            self.path.clear();
            self.selected = self
                .groups
                .iter()
                .position(|g| g.contains(&p))
                .unwrap_or_default();
        }
    }
    pub(super) fn contains(&self, p: &Point) -> bool {
        self.groups
            .get(self.selected)
            .is_some_and(|g| g.contains(p))
    }
    pub(super) fn overlay(&self, painter: &Painter, radius: f32, screen: impl Fn(Point) -> Pos2) {
        if self.path.len() > 1 {
            let path: Vec<_> = self.path.iter().copied().map(&screen).collect();
            painter.add(Shape::line(path.clone(), Stroke::new(4., Color32::WHITE)));
            painter.add(Shape::line(path, Stroke::new(2., theme::WINE)));
        }
        for p in [self.start, self.end].into_iter().flatten() {
            painter.circle_stroke(screen(p), radius + 3., Stroke::new(2.5, theme::WINE));
        }
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.label(theme::bold("Зв’язки між бісеринами", 16.));
        if self.groups.is_empty() {
            ui.label("Спочатку зафарбуйте бісерини на схемі.");
            return;
        }
        ui.label(format!("Окремих ділянок · {}", self.groups.len()));
        ui.small("Враховано лише зафарбовані місця. Пропуски можуть бути частиною задуму.");
        ui.horizontal(|ui| {
            let count = self.groups.len();
            let mut number = self.selected + 1;
            if ui.add_enabled(number > 1, Button::new("Назад")).clicked() {
                number = number.saturating_sub(1);
            }
            ui.add(DragValue::new(&mut number).range(1..=count));
            ui.label(format!("із {count}"));
            if ui
                .add_enabled(number < count, Button::new("Далі"))
                .clicked()
            {
                number = (number + 1).min(count);
            }
            if number != self.selected + 1 {
                self.selected = number.saturating_sub(1);
                self.reset();
            }
        });
        if let Some(group) = self.groups.get(self.selected) {
            ui.strong(format!("Підсвічено · {} шт.", group.len()));
        }
        ui.separator();
        ui.label(theme::bold("Перевірити перехід", 15.));
        match (self.start, self.end) {
            (None, _) => {
                ui.label("Клацніть дві зафарбовані бісерини на схемі.");
            }
            (Some(_), None) => {
                ui.label("Тепер виберіть кінцеву бісерину.");
            }
            _ if self.path.is_empty() => {
                ui.colored_label(
                    theme::WINE,
                    "Між цими точками немає шляху через зафарбованих сусідів.",
                );
            }
            _ => {
                ui.strong(format!("Кроків між точками · {}", self.path.len() - 1));
            }
        }
        if self.start.is_some() && ui.button("Скинути точки").clicked() {
            self.reset();
        }
        ui.small("Показано найкоротший шлях по сітці. Прохід голки та міцність кріплень залежать від техніки.");
    }
    fn reset(&mut self) {
        self.start = None;
        self.end = None;
        self.path.clear();
    }
}
impl Studio {
    pub(super) fn inspect_links(&mut self, ui: &mut Ui) {
        if self.editor.previewing() {
            ui.label("Застосуйте зміни конструкції або поверніться до малюнка.");
            return;
        }
        if self
            .report
            .as_ref()
            .is_none_or(|r| r.revision != self.editor.revision)
        {
            self.report = Some(Report::new(&self.editor));
        }
        if let Some(report) = &mut self.report {
            ScrollArea::vertical()
                .id_salt("links")
                .show(ui, |ui| report.panel(ui));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Grid;

    #[test]
    fn choosing_and_restarting_a_route_keeps_the_document_unchanged() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(4, 1);
        e.create();
        e.stroke([(0, 0), (1, 0), (3, 0)], Some(1), None);
        e.finish_stroke();
        let revision = e.revision;
        let mut report = Report::new(&e);
        assert!(report.contains(&(3, 0)));
        report.click(&e, (2, 0));
        assert!(report.start.is_none());
        report.click(&e, (0, 0));
        report.click(&e, (1, 0));
        assert_eq!(report.path, [(0, 0), (1, 0)]);
        report.click(&e, (3, 0));
        report.click(&e, (1, 0));
        assert!(report.path.is_empty());
        assert_eq!(report.end, Some((1, 0)));
        assert_eq!(e.revision, revision);
    }
}
