//! Inspect painted components and preview optional connections.
mod thread;
use super::{Studio, theme};
use crate::route::Route;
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
    local: thread::LocalCopy,
    pub(super) route: Option<Route>,
    pub(super) revision: u64,
    groups: Vec<BTreeSet<Point>>,
    selected: usize,
    singles: Vec<connections::SingleGap>,
    single: Option<usize>,
    focus: Option<Point>,
    start: Option<Point>,
    end: Option<Point>,
    path: Vec<Point>,
    gaps: Vec<Point>,
}
impl Report {
    fn new(e: &Editor) -> Self {
        let groups = connections::groups(e);
        Self {
            local: Default::default(),
            route: None,
            singles: connections::single_gaps(e, &groups),
            single: None,
            focus: None,
            revision: e.revision,
            groups,
            selected: 0,
            start: None,
            end: None,
            path: vec![],
            gaps: vec![],
        }
    }
    pub(super) fn click(&mut self, e: &Editor, p: Point) {
        if self.revision != e.revision {
            return;
        }
        if let Some(route) = &mut self.route {
            route.pick(e, p);
            return;
        }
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
    fn show_gap(&mut self, index: usize) {
        self.reset();
        if let Some(gap) = self.singles.get(index) {
            self.single = Some(index);
            self.focus = Some(gap.point);
            self.gaps.push(gap.point);
        }
    }
    pub(super) fn take_focus(&mut self) -> Option<Point> {
        self.focus.take()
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
        if let Some(route) = &self.route {
            return route.current().is_none_or(|(_, point, _)| point == *p);
        }
        if let Some(gap) = self.single.and_then(|i| self.singles.get(i)) {
            return gap
                .groups
                .iter()
                .any(|&id| self.groups.get(id).is_some_and(|g| g.contains(p)));
        }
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
        if let Some(route) = &self.route {
            thread::draw(route, painter, radius, screen);
            return;
        }
        if self.path.len() > 1 {
            let path: Vec<_> = self.path.iter().copied().map(&screen).collect();
            painter.add(Shape::line(path.clone(), Stroke::new(4., Color32::WHITE)));
            painter.add(Shape::line(path, Stroke::new(2., theme::WINE)));
        }
        for &p in &self.gaps {
            if self.single.is_some() {
                painter.circle_stroke(screen(p), radius.max(5.) + 5., Stroke::new(2., theme::WINE));
            }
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
    fn single_panel(&mut self, ui: &mut Ui, editor: &mut Editor, color: usize, index: usize) {
        let count = self.singles.len();
        ui.strong("Одна бісерина");
        ui.horizontal(|ui| {
            if ui.add_enabled(index > 0, Button::new("Назад")).clicked() {
                self.show_gap(index.saturating_sub(1));
            }
            ui.label(format!("{} із {count}", index + 1));
            if ui
                .add_enabled(index + 1 < count, Button::new("Далі"))
                .clicked()
            {
                self.show_gap(index + 1);
            }
        });
        if let Some(gap) = self.single.and_then(|i| self.singles.get(i)) {
            ui.label(format!("Об’єднає ділянок · {}", gap.groups.len()));
        }
        ui.small("Виберіть колір унизу. Навмисний пропуск можна залишити.");
        if ui.button("Додати бісерину").clicked() && self.fill(editor, color) {
            *self = Self::new(editor);
            ui.ctx().request_repaint();
            return;
        }
        if ui.button("До огляду ділянок").clicked() {
            self.reset();
        }
    }
    fn panel(
        &mut self,
        ui: &mut Ui,
        editor: &mut Editor,
        color: usize,
        path: Option<&std::path::Path>,
    ) {
        if self.route.is_some() {
            self.thread_panel(ui, editor, path);
            return;
        }
        ui.label(theme::bold("Зв’язки між бісеринами", 16.));
        if self.groups.is_empty() {
            ui.label("Спочатку зафарбуйте бісерини на схемі.");
            return;
        }
        if ui.button("Маршрут нитки").clicked() {
            self.start_route(editor, path);
            return;
        }
        ui.label(format!("Окремих ділянок · {}", self.groups.len()));
        if let Some(index) = self.single {
            self.single_panel(ui, editor, color, index);
            return;
        }
        if !self.singles.is_empty()
            && ui
                .button(format!("Одна бісерина · {}", self.singles.len()))
                .on_hover_text("Показати місця, де одна бісерина з’єднає кілька ділянок")
                .clicked()
        {
            self.show_gap(0);
            ui.ctx().request_repaint();
            return;
        }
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
        self.single = None;
        self.focus = None;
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
        let path = if self.dirty() {
            None
        } else {
            self.files.bookmarks.route_path()
        };
        if let Some(report) = &mut self.report {
            ScrollArea::vertical().id_salt("links").show(ui, |ui| {
                report.panel(ui, &mut self.editor, self.color, path.as_deref())
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Grid;
    #[test]
    fn saved_walk_returns_on_reopen_and_can_be_forgotten() -> Result<(), Box<dyn std::error::Error>>
    {
        use crate::app::{guide::bookmarks::Bookmarks, tests::click};
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("Гердан.biser");
        let book = dir.path().join("bookmarks.json");
        let ctx = Context::default();
        theme::setup(&ctx);
        let mut s = Studio::new();
        s.files.bookmarks = Bookmarks::open(book.clone())?;
        s.editor.draft = Grid::Free(3, 1);
        s.editor.create();
        s.editor.stroke([(0, 0), (1, 0)], Some(2), None);
        s.editor.finish_stroke();
        s.files.path = Some(file.clone());
        assert!(s.save(false));
        s.tab = Tab::Links;
        click(&ctx, &mut s, "Маршрут нитки")?;
        let report = s.report.as_mut().ok_or("report")?;
        report.click(&s.editor, (0, 0));
        report.click(&s.editor, (1, 0));
        click(&ctx, &mut s, "Плести")?;
        click(&ctx, &mut s, "Наступна")?;
        click(&ctx, &mut s, "Зберегти маршрут")?;
        assert!(!s.dirty());
        let mut next = Studio::new();
        next.files.bookmarks = Bookmarks::open(book)?;
        next.open_path(file);
        next.tab = Tab::Links;
        click(&ctx, &mut next, "Маршрут нитки")?;
        assert_eq!(next.active_route().map(|r| r.steps.len()), Some(2));
        assert_eq!(
            next.active_route().and_then(|r| r.current()),
            Some((1, (1, 0), 1))
        );
        click(&ctx, &mut next, "Забути маршрут…")?;
        click(&ctx, &mut next, "Так, забути")?;
        assert!(!next.files.bookmarks.route_path().ok_or("path")?.exists());
        assert_eq!(next.active_route().map(|r| r.steps.len()), Some(2));
        assert!(!next.dirty());
        Ok(())
    }
    #[test]
    fn thread_undo_never_changes_the_drawing_and_revisiting_links_keeps_steps() -> Result<(), String>
    {
        use crate::app::tests::{click, frame};
        let ctx = Context::default();
        theme::setup(&ctx);
        let mut s = Studio::new();
        s.editor.draft = Grid::Free(3, 1);
        s.editor.create();
        s.editor.stroke([(0, 0), (1, 0), (2, 0)], Some(1), None);
        s.editor.finish_stroke();
        let revision = s.editor.revision;
        s.tab = Tab::Links;
        click(&ctx, &mut s, "Маршрут нитки")?;
        s.undo();
        assert_eq!(revision, s.editor.revision);
        let report = s.report.as_mut().ok_or("report")?;
        report.click(&s.editor, (0, 0));
        report.click(&s.editor, (2, 0));
        click(&ctx, &mut s, "Додати перехід")?;
        assert_eq!(s.history_buttons(), (true, false));
        s.undo();
        assert_eq!(s.history_buttons(), (true, true));
        s.redo();
        s.tab = Tab::Scheme;
        frame(&ctx, &mut s, vec![], vec![]);
        s.tab = Tab::Links;
        frame(&ctx, &mut s, vec![], vec![]);
        assert_eq!(s.active_route().map(|r| r.steps.len()), Some(3));
        assert_eq!(revision, s.editor.revision);
        s.editor.clear_colors();
        frame(&ctx, &mut s, vec![], vec![]);
        assert!(s.active_route().is_none());
        Ok(())
    }

    #[test]
    fn browse_single_gaps_without_painting_or_losing_the_original_colors() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(5, 1);
        e.create();
        e.stroke([(0, 0), (2, 0), (4, 0)], Some(1), None);
        e.finish_stroke();
        let original = e.colors().clone();
        let mut r = Report::new(&e);
        r.show_gap(0);
        assert_eq!(r.gaps, [(1, 0)]);
        assert!(r.contains(&(2, 0)) && !r.contains(&(4, 0)));
        r.show_gap(1);
        assert_eq!(r.take_focus(), Some((3, 0)));
        assert_eq!(r.take_focus(), None);
        assert_eq!(e.colors(), &original);
        assert!(r.fill(&mut e, 4));
        assert_eq!(e.colors().get(&(3, 0)), Some(&4));
        assert_eq!(Report::new(&e).singles.len(), 1);
        e.undo();
        assert_eq!(e.colors(), &original);
        r.reset();
        assert!(r.gaps.is_empty() && r.single.is_none());
    }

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
