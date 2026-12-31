//! The draft route is local to one drawing revision.
mod storage;
use super::{Report, Studio, Tab, theme};
use crate::{
    editor::Editor,
    pattern::Point,
    route::{Hint, Route},
};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct LocalCopy {
    path: Option<std::path::PathBuf>,
    saved: Option<Vec<Point>>,
    cursor: Option<usize>,
    error: String,
    confirm: bool,
}

impl LocalCopy {
    fn controls(&mut self, ui: &mut Ui, path: Option<&std::path::Path>, route: &Route) {
        let Some(path) = path else {
            ui.small("Для локального збереження маршруту збережіть схему через Ctrl+S.");
            return;
        };
        if self.path.as_deref() != Some(path) {
            *self = Self {
                path: Some(path.to_owned()),
                ..Default::default()
            };
        }
        let saved = self.saved.as_ref() == Some(&route.steps)
            && self.cursor == route.current().map(|(i, _, _)| i);
        if saved {
            ui.strong("Маршрут збережено локально");
        } else if ui
            .add_enabled(
                !route.steps.is_empty() && route.proposal.is_empty(),
                Button::new("Зберегти маршрут"),
            )
            .on_hover_text("Замінити локальну копію для цієї версії схеми")
            .clicked()
        {
            match storage::save(path, route) {
                Ok(()) => {
                    self.saved = Some(route.steps.clone());
                    self.cursor = route.current().map(|(i, _, _)| i);
                    self.error.clear();
                    self.confirm = false;
                }
                Err(err) => self.error = format!("Не вдалося зберегти маршрут. {err}"),
            }
        }
        if let Some(saved) = &self.saved {
            if let Some(cursor) = self.cursor {
                ui.small(format!(
                    "Збережено на кроці {} із {}",
                    cursor + 1,
                    saved.len()
                ));
            } else {
                ui.small(format!("Збережено кроків · {}", saved.len()));
            }
            if self.confirm {
                ui.label("Видалити локальну копію? Кроки залишаться на полотні.");
                ui.horizontal(|ui| {
                    if ui.button("Так, забути").clicked() {
                        match std::fs::remove_file(path) {
                            Ok(()) => {
                                self.saved = None;
                                self.error.clear();
                            }
                            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                                self.saved = None
                            }
                            Err(err) => self.error = format!("Не вдалося видалити маршрут. {err}"),
                        }
                        self.confirm = false;
                    }
                    if ui.button("Залишити").clicked() {
                        self.confirm = false;
                    }
                });
            } else if ui.button("Забути маршрут…").clicked() {
                self.confirm = true;
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(theme::WINE, &self.error);
        }
    }
}

fn weave(ui: &mut Ui, route: &mut Route, e: &Editor, focus: &mut Option<Point>) {
    let Some((index, p, pass)) = route.current() else {
        return;
    };
    let total = route.steps.len();
    let mut step = index + 1;
    ui.strong(format!("Крок {step} із {total}"));
    ui.add(
        ProgressBar::new(step as f32 / total as f32)
            .desired_height(7.)
            .fill(theme::WINE),
    );
    if let Some(&color) = e.colors().get(&p)
        && let Some(swatch) = e.palette().0.get(color)
    {
        let [r, g, b] = swatch.rgb;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(32., 32.), Sense::hover());
            ui.painter().circle(
                rect.center(),
                14.,
                Color32::from_rgb(r, g, b),
                Stroke::new(1., theme::MUTED),
            );
            ui.label(theme::bold(
                &format!("{}  #{r:02X}{g:02X}{b:02X}", char::from(b'A' + color as u8)),
                17.,
            ));
        });
        if !swatch.code.is_empty() {
            ui.label(format!("Артикул · {}", swatch.code));
        }
    }
    ui.strong(format!("Ряд {} · прохід №{pass}", p.1 + 1));
    ui.horizontal(|ui| {
        if ui.add_enabled(step > 1, Button::new("Попередня")).clicked() {
            step -= 1;
        }
        if ui
            .add_enabled(step < total, Button::new("Наступна"))
            .clicked()
        {
            step += 1;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Крок");
        ui.add(DragValue::new(&mut step).range(1..=total));
        if ui.button("Показати").clicked() {
            *focus = Some(p);
        }
    });
    if step != index + 1 {
        route.seek(step - 1);
        *focus = route.current().map(|(_, point, _)| point);
    }
    if index + 1 == total {
        ui.strong("Остання бісерина маршруту");
    }
    ui.small("Пробіл — далі, Backspace — назад. Синє кільце позначає наступну бісерину.");
    if ui.button("Редагувати маршрут").clicked() {
        route.edit();
    }
}

impl Studio {
    pub(in crate::app) fn weave_key(&mut self, key: Key) -> bool {
        let Some(route) = self.active_route() else {
            return false;
        };
        let Some((index, _, _)) = route.current() else {
            return false;
        };
        let next = match key {
            Key::Space | Key::ArrowRight => index + 1,
            Key::Backspace | Key::ArrowLeft => index.saturating_sub(1),
            _ => return false,
        };
        route.seek(next);
        let focus = route.current().map(|(_, p, _)| p);
        if let Some(report) = &mut self.report {
            report.focus = focus;
        }
        true
    }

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
    pub(super) fn start_route(&mut self, e: &Editor, path: Option<&std::path::Path>) {
        self.reset();
        self.local = LocalCopy {
            path: path.map(std::path::Path::to_owned),
            ..Default::default()
        };
        if let Some(path) = path {
            match storage::load(path, e) {
                Ok(Some(route)) => {
                    self.local.saved = Some(route.steps.clone());
                    self.local.cursor = route.current().map(|(i, _, _)| i);
                    self.focus = route
                        .current()
                        .map(|(_, point, _)| point)
                        .or_else(|| route.steps.last().copied());
                    self.route = Some(route);
                    return;
                }
                Ok(None) => {}
                Err(err) => self.local.error = format!("Не вдалося відновити маршрут. {err}"),
            }
        }
        self.route = Some(Route::new(e));
    }
    pub(super) fn thread_panel(&mut self, ui: &mut Ui, e: &Editor, path: Option<&std::path::Path>) {
        let Some(route) = self.route.as_mut() else {
            return;
        };
        if route.current().is_some() {
            ui.strong("Плетіння за маршрутом");
            weave(ui, route, e, &mut self.focus);
            self.local.controls(ui, path, route);
            return;
        }
        ui.strong("Маршрут нитки");
        if !route.steps.is_empty() && route.proposal.is_empty() && ui.button("Плести").clicked()
        {
            route.seek(0);
            self.focus = route.steps.first().copied();
            return;
        }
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
        self.local.controls(ui, path, route);
        ui.separator();
        ui.small("Зелене кільце — початок, бордове — остання точка. Золоті позначки показують повторні проходи.");
        ui.small(
            "Перевіряється сусідство на сітці. Можливість проходу голки залежить від техніки.",
        );
        ui.small("Зберігайте зміни маршруту перед редагуванням або закриттям схеми.");
        if ui.button("Вийти з маршруту").clicked() {
            self.route = None;
        }
    }
}

pub(super) fn draw(route: &Route, painter: &Painter, radius: f32, screen: impl Fn(Point) -> Pos2) {
    let Some(&last) = route.steps.last() else {
        return;
    };
    if let Some((i, p, _)) = route.current() {
        let center = screen(p);
        let size = radius.max(4.) + 4.;
        if let Some(&next) = route.steps.get(i + 1) {
            painter.circle_stroke(
                screen(next),
                radius.max(3.) + 1.,
                Stroke::new(2., Color32::from_rgb(32, 112, 193)),
            );
        }
        painter.circle_stroke(center, size, Stroke::new(5., Color32::WHITE));
        painter.circle_stroke(center, size, Stroke::new(3., theme::WINE));
        return;
    }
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
