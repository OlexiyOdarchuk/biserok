//! Preview the new strands separately from the drawing until explicitly applied.
use super::{Studio, theme};
use crate::editor::fringe::{Fringe, Style, Tail};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Settings {
    shape: Fringe,
    accent: Option<usize>,
}

impl Studio {
    pub(super) fn fringe_menu(&mut self, ui: &mut Ui) {
        let button = ui
            .button("Торочки…")
            .on_hover_text("Додати низки під вершинами останнього ярусу");
        Popup::from_toggle_button_response(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(332.);
                ui.heading("Торочки по нижньому краю");
                let settings = &mut self.fringe;
                let config = &mut settings.shape;
                ui.horizontal_wrapped(|ui| {
                    for (style, label) in [
                        (Style::Straight, "Рівні"),
                        (Style::Center, "Центр"),
                        (Style::Edges, "Краї"),
                        (Style::Alternate, "Зигзаг"),
                    ] {
                        ui.selectable_value(&mut config.style, style, label);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Довжина");
                    if config.style != Style::Straight {
                        ui.add(DragValue::new(&mut config.short).range(1..=config.long));
                        ui.label("–");
                    }
                    ui.add(DragValue::new(&mut config.long).range(1..=100));
                    config.short = config.short.min(config.long);
                    ui.label("шт.");
                });
                let colors = theme::swatches(&self.editor);
                let mut accent = settings.accent.is_some();
                if ui
                    .checkbox(&mut accent, "Інший колір на кінчиках")
                    .changed()
                {
                    settings.accent = accent.then_some((self.color + 1) % colors.len());
                }
                if let Some(tip) = &mut settings.accent {
                    Grid::new("tip-swatches")
                        .num_columns(12)
                        .spacing([4., 4.])
                        .show(ui, |ui| {
                            for (i, &color) in colors.iter().enumerate() {
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::splat(22.), Sense::click());
                                ui.painter().circle(
                                    rect.center(),
                                    8.,
                                    color,
                                    Stroke::new(1., theme::LINE),
                                );
                                if i == *tip {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        10.,
                                        Stroke::new(2., theme::WINE),
                                    );
                                }
                                if response
                                    .on_hover_text(char::from(b'A' + i as u8).to_string())
                                    .clicked()
                                {
                                    *tip = i;
                                }
                                if (i + 1) % 12 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                }
                let plan = self.editor.fringe_plan(*config);
                if plan.is_empty() {
                    ui.label("На всіх нижніх вершинах уже є низки.");
                } else if let Some(&body) = colors.get(self.color) {
                    let tip = settings
                        .accent
                        .and_then(|i| colors.get(i))
                        .copied()
                        .unwrap_or(body);
                    preview(ui, &plan, body, tip);
                    let count: usize = plan.iter().map(|t| usize::from(t.count)).sum();
                    ui.label(format!("Нових низок {} · бісерин {count}", plan.len()));
                    ui.small("Наявні низки залишаться без змін.");
                }
                let shape = *config;
                let accent = settings.accent;
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!plan.is_empty(), Button::new("Додати торочки"))
                        .clicked()
                    {
                        if self.editor.add_fringe(shape, self.color, accent) {
                            self.fit();
                        }
                        ui.close();
                    }
                    if ui.button("Скасувати").clicked() {
                        ui.close();
                    }
                });
            });
    }
}

fn preview(ui: &mut Ui, plan: &[Tail], body: Color32, tip: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.), Sense::hover());
    ui.painter().rect_filled(rect, 6., theme::PAPER);
    let (Some(first), Some(last)) = (plan.first(), plan.last()) else {
        return;
    };
    let pitch = 2 * crate::pattern::HALF;
    let width = (last.anchor.0 - first.anchor.0) / pitch + 1;
    let dx = (rect.width() / width as f32).min(28.);
    let height = plan.iter().map(|t| t.count).max().unwrap_or(1);
    let dy = (70. / f32::from(height)).min(14.);
    for tail in plan {
        let column = (tail.anchor.0 - first.anchor.0) / pitch;
        let x = rect.center().x + (column as f32 - (width - 1) as f32 / 2.) * dx;
        for n in 1..=tail.count {
            let pos = pos2(x, rect.top() + 5. + (f32::from(n) - 0.5) * dy);
            let color = if n == tail.count { tip } else { body };
            ui.painter().circle(
                pos,
                dx.min(dy) * 0.45,
                color,
                Stroke::new(dy.min(1.) * 0.5, Color32::from_black_alpha(50)),
            );
        }
    }
}
