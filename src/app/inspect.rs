//! Inspect painted components and preview optional connections.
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
    gaps: Vec<Point>,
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
            gaps: vec![],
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
            let graph = Connections::new(e);
            if self.contains(&p) {
                self.path = graph.path(e, start, p).unwrap_or_default();
            } else if let Some(route) = graph.bridge(e, [start], |q| q == p) {
                self.preview(e, route);
            }
        } else {
            self.reset();
            self.start = Some(p);

            self.selected = self
                .groups
                .iter()
                .position(|g| g.contains(&p))
                .unwrap_or_default();
        }
    }
    fn preview(&mut self, e: &Editor, route: Vec<Point>) {
        self.start = route.first().copied();
        self.end = route.last().copied();
        self.gaps = route
            .iter()
            .copied()
            .filter(|p| !e.colors().contains_key(p))
            .collect();
        self.path = route;
    }
    fn nearest(&mut self, e: &Editor) {
        self.reset();
        if let Some(group) = self.groups.get(self.selected)
            && let Some(route) =
                Connections::new(e).bridge(e, group.iter().copied(), |p| !group.contains(&p))
        {
            self.preview(e, route);
        }
    }
    fn fill(&self, e: &mut Editor, color: usize) -> bool {
        self.revision == e.revision
            && color < e.palette().0.len()
            && !self.gaps.is_empty()
            && e.apply_fragment(&crate::motif::Fragment {
                remove: Default::default(),
                insert: self.gaps.iter().map(|&p| (p, color)).collect(),
            })
    }
    pub(super) fn contains(&self, p: &Point) -> bool {
        self.groups
            .get(self.selected)
            .is_some_and(|g| g.contains(p))
    }
    pub(super) fn overlay(
        &self,
        painter: &Painter,
        radius: f32,
        color: Color32,
        screen: impl Fn(Point) -> Pos2,
    ) {
        if self.path.len() > 1 {
            let path: Vec<_> = self.path.iter().copied().map(&screen).collect();
            painter.add(Shape::line(path.clone(), Stroke::new(4., Color32::WHITE)));
            painter.add(Shape::line(path, Stroke::new(2., theme::WINE)));
        }
        for &p in &self.gaps {
            painter.circle(
                screen(p),
                radius.max(2.),
                color,
                Stroke::new(1., Color32::WHITE),
            );
            painter.circle_stroke(
                screen(p),
                radius.max(2.) + 1.,
                Stroke::new(1.5, theme::WINE),
            );
        }
        for p in [self.start, self.end].into_iter().flatten() {
            painter.circle_stroke(screen(p), radius + 3., Stroke::new(2.5, theme::WINE));
        }
    }
    fn panel(&mut self, ui: &mut Ui, editor: &mut Editor, color: usize) {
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
        if self.groups.len() > 1
            && ui
                .button("Знайти з’єднання")
                .on_hover_text(
                    "З’єднати виділену ділянку з іншою з найменшою кількістю нових бісерин",
                )
                .clicked()
        {
            self.nearest(editor);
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
            _ if !self.gaps.is_empty() => {
                ui.strong(format!("Бракує бісерин · {}", self.gaps.len()));
                ui.small("Оберіть колір унизу. Зафарбовані місця залишаться без змін.");
                if ui.button("Заповнити пропуски").clicked() && self.fill(editor, color)
                {
                    *self = Self::new(editor);
                    ui.ctx().request_repaint();
                    return;
                }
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
        ui.small("З’єднання підбирається по сітці. Прохід голки та міцність кріплень залежать від техніки.");
    }
    fn reset(&mut self) {
        self.start = None;
        self.end = None;
        self.path.clear();
        self.gaps.clear();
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
                .show(ui, |ui| report.panel(ui, &mut self.editor, self.color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Grid;

    #[test]
    fn palette_keeps_connection_preview_active() {
        let mut s = Studio::new();
        s.tab = Tab::Links;
        s.choose_color(7);
        assert_eq!(s.color, 7);
        assert!(s.tab == Tab::Links);
    }
    #[test]
    fn preview_and_repair_are_explicit_reversible_and_revision_bound() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(7, 1);
        e.create();
        e.stroke([(0, 0), (2, 0), (6, 0)], Some(1), None);
        e.finish_stroke();
        let before = e.colors().clone();
        e.mirror = true;
        let mut report = Report::new(&e);
        report.nearest(&e);
        assert_eq!(report.gaps, [(1, 0)]);
        assert_eq!(e.colors(), &before);
        assert!(report.fill(&mut e, 3));
        assert_eq!(e.colors().len(), 4);
        assert_eq!(e.colors().get(&(1, 0)), Some(&3));
        e.undo();
        assert_eq!(e.colors(), &before);
        assert!(!report.fill(&mut e, 3));
        report = Report::new(&e);
        report.click(&e, (2, 0));
        report.click(&e, (6, 0));
        assert_eq!(report.gaps, [(3, 0), (4, 0), (5, 0)]);
        assert!(report.fill(&mut e, 4));
        e.undo();
        assert_eq!(e.colors(), &before);
        report.reset();
        assert!(report.gaps.is_empty());
    }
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
        assert_eq!(report.gaps, [(2, 0)]);
        assert_eq!(report.end, Some((1, 0)));
        assert_eq!(e.revision, revision);
    }
}
