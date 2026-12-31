//! The draft route is local to one drawing revision.
use super::{Report, Studio, Tab, theme};
use crate::{
    editor::Editor,
    pattern::Point,
    route::{Hint, Route},
};
use eframe::egui::*;

impl Studio {
    pub(in crate::app) fn active_route(&mut self) -> Option<&mut Route> {
        if self.tab != Tab::Links || self.editor.previewing() || self.guide.active {
            return None;
        }
        self.report
            .as_mut()
            .filter(|r| r.revision == self.editor.revision)?
            .route
            .as_mut()
    }
}

impl Report {
    pub(super) fn thread_panel(&mut self, ui: &mut Ui, e: &Editor) {
        let Some(route) = self.route.as_mut() else {
            return;
        };
        ui.strong("Маршрут нитки");
        if route.steps.is_empty() {
            ui.label("Клацніть першу зафарбовану бісерину, потім наступну.");
        } else {
            ui.label(format!(
                "Кроків · {}    Повторних · {}",
                route.steps.len(),
                route.repeats()
            ));
            if let Some(&p) = route.steps.last() {
                ui.label(format!("Ряд {} · прохід №{}", p.1 + 1, route.count(&p)));
                if ui.button("Показати останню").clicked() {
                    self.focus = Some(p);
                }
            }
        }
        if !route.proposal.is_empty() {
            ui.label(format!(
                "Точки не сусідні. Додати найкоротший шлях на {} кроків?",
                route.proposal.len()
            ));
            ui.horizontal(|ui| {
                if ui.button("Додати перехід").clicked() {
                    route.accept();
                }
                if ui.button("Відхилити").clicked() {
                    route.dismiss();
                }
            });
        }
        let message = match route.hint {
            Hint::None => "",
            Hint::Same => "Ви вже тут. Виберіть наступну бісерину.",
            Hint::Disconnected => "Немає шляху через зафарбованих сусідів. Виберіть іншу точку.",
            Hint::Empty => "Це порожнє місце. Виберіть зафарбовану бісерину.",
        };
        if !message.is_empty() {
            ui.colored_label(theme::WINE, message);
        }
        let (back, forward) = route.history();
        ui.horizontal(|ui| {
            if ui.add_enabled(back, Button::new("Назад")).clicked() {
                route.undo();
            }
            if ui.add_enabled(forward, Button::new("Повернути")).clicked() {
                route.redo();
            }
        });
        if ui
            .add_enabled(!route.steps.is_empty(), Button::new("Копіювати маршрут"))
            .on_hover_text("Крок, ряд, місце зліва, літера кольору, номер проходу")
            .clicked()
        {
            ui.ctx().copy_text(route.table(e));
        }
        ui.separator();
        ui.small("Зелене кільце — початок, бордове — остання точка. Золоті позначки показують повторні проходи.");
        ui.small(
            "Перевіряється сусідство на сітці. Можливість проходу голки залежить від техніки.",
        );
        ui.small(
            "Маршрут зберігається до зміни малюнка або закриття схеми. До файла не записується.",
        );
        if ui.button("Завершити й очистити").clicked() {
            self.route = None;
        }
    }
}

pub(super) fn draw(route: &Route, painter: &Painter, radius: f32, screen: impl Fn(Point) -> Pos2) {
    let Some(&last) = route.steps.last() else {
        return;
    };
    let gold = Color32::from_rgb(202, 125, 12);
    if route.steps.len() > 1 {
        let line: Vec<_> = route.steps.iter().copied().map(&screen).collect();
        painter.add(Shape::line(line.clone(), Stroke::new(4., Color32::WHITE)));
        painter.add(Shape::line(line, Stroke::new(2., theme::WINE)));
    }
    for (&p, n) in route.revisited() {
        let pos = screen(p);
        painter.circle_stroke(pos, radius + 1., Stroke::new(2., gold));
        if radius >= 7. {
            painter.circle_filled(pos, 7., Color32::WHITE);
            painter.text(
                pos,
                Align2::CENTER_CENTER,
                n.to_string(),
                FontId::proportional(11.),
                theme::DARK,
            );
        }
    }
    if let Some(&p) = route.steps.first() {
        painter.circle_stroke(
            screen(p),
            radius + 3.,
            Stroke::new(2., Color32::from_rgb(15, 123, 91)),
        );
    }
    if !route.proposal.is_empty() {
        let mut prev = last;
        for &p in &route.proposal {
            painter.line_segment(
                [screen(prev), screen(p)],
                Stroke::new(2., Color32::from_rgb(32, 112, 193)),
            );
            prev = p;
        }
    }
    painter.circle_stroke(screen(last), radius + 5., Stroke::new(2., theme::WINE));
}
