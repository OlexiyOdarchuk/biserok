use super::Studio;
use super::theme::{COLORS, LINE, MUTED, WINE, bold};
use crate::pattern::{Grid, Tier};
use eframe::egui::{self, *};
impl Studio {
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.materials, false, "Схема");
            ui.selectable_value(&mut self.materials, true, "Матеріали");
        });
        ui.separator();
        if self.materials {
            for (i, c) in COLORS.iter().enumerate() {
                let n = self.editor.colors().values().filter(|&&v| v == i).count();
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(19.), Sense::hover());
                    ui.painter()
                        .circle(rect.center(), 8., *c, Stroke::new(1., LINE));
                    ui.monospace(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()));
                    ui.label(format!("{n} шт."));
                });
            }
            ui.label(format!(
                "Порожніх місць   {}",
                self.editor.points().len() - self.editor.colors().len()
            ));
            return;
        }
        ui.add_space(4.);
        ui.label(bold("Конструкція", 17.));
        ui.horizontal(|ui| {
            if ui
                .selectable_label(matches!(self.editor.draft, Grid::Tiers(..)), "Силянка")
                .clicked()
                && !matches!(self.editor.draft, Grid::Tiers(..))
            {
                self.editor.draft =
                    Grid::Tiers(9, vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)]);
            }
            if ui
                .selectable_label(matches!(self.editor.draft, Grid::Loom(..)), "Гердан")
                .clicked()
                && !matches!(self.editor.draft, Grid::Loom(..))
            {
                self.editor.draft = Grid::Loom(48, 18);
            }
        });
        egui::Grid::new("parameters").num_columns(2).show(ui, |ui| {
            let mut field = |name: &str, n: &mut i32, max, min| {
                ui.label(name);
                ui.add(DragValue::new(n).range(min..=max));
                ui.end_row();
            };
            match &mut self.editor.draft {
                Grid::Tiers(w, _) => {
                    field("Ромбів у ряду", w, 60, 1);
                }
                Grid::Loom(w, h) => {
                    field("Стовпців", w, 300, 1);
                    field("Рядів", h, 300, 1);
                }
            }
        });
        if matches!(self.editor.draft, Grid::Tiers(..)) {
            ui.horizontal(|ui| {
                ui.label("Вигляд");
                let flat = ui
                    .selectable_value(&mut self.curved, false, "Прямо")
                    .changed();
                if flat
                    | ui.selectable_value(&mut self.curved, true, "Дуга")
                        .on_hover_text("Умовний вигляд комірця. Кількість бісеру не змінюється.")
                        .changed()
                {
                    self.fit();
                }
            });
        }
        if let Grid::Tiers(_, rows) = &mut self.editor.draft {
            if ui.button("Зразок   5×5  /  7×7  /  9×9").clicked() {
                self.curved = true;
                *rows = vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)];
            }
            let mut remove = None;
            let can_remove = rows.len() > 1;
            ui.add_space(3.);
            egui::Grid::new("tiers")
                .min_col_width(18.)
                .spacing([8., 6.])
                .show(ui, |ui| {
                    for (title, hint) in [
                        ("Ярус", "Порядок згори вниз"),
                        ("Ромб", "Розмір на сітці"),
                        ("Бік", "Бісерин на стороні разом із вершинами"),
                        (
                            "Перехід",
                            "Додаткові бісерини перед ярусом. 0 означає спільну вершину.",
                        ),
                    ] {
                        ui.label(RichText::new(title).size(12.).color(MUTED))
                            .on_hover_text(hint);
                    }
                    ui.end_row();
                    for (i, tier) in rows.iter_mut().enumerate() {
                        ui.label(bold(&(i + 1).to_string(), 14.));
                        ComboBox::from_id_salt(("size", i))
                            .width(70.)
                            .selected_text(format!("{0}×{0}", tier.size))
                            .show_ui(ui, |ui| {
                                for n in (3..=19).step_by(2) {
                                    ui.selectable_value(&mut tier.size, n, format!("{n}×{n}"));
                                }
                            });
                        ui.label((tier.size / 2 + 1).to_string())
                            .on_hover_text("Бісерин на стороні разом із вершинами");
                        if i == 0 {
                            ui.weak("—");
                        } else {
                            ui.add(DragValue::new(&mut tier.bridge).range(0..=100))
                                .on_hover_text(
                                    "Кількість бісерин у вертикальній низці перед цим ярусом",
                                );
                        }
                        if can_remove
                            && ui
                                .small_button("×")
                                .on_hover_text("Видалити ярус")
                                .clicked()
                        {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
            if let Some(i) = remove {
                rows.remove(i);
                if let Some(t) = rows.first_mut() {
                    t.bridge = 0;
                }
            }
            ui.horizontal(|ui| {
                let size = rows.last().map_or(5, |t| t.size);
                if ui
                    .add_enabled(rows.len() < 12, Button::new("+ Ярус"))
                    .on_hover_text("Повторити розмір останнього ярусу")
                    .clicked()
                {
                    rows.push(Tier::new(size, 0));
                }
                if ui
                    .add_enabled(rows.len() < 12 && size < 19, Button::new("+ Ширший ярус"))
                    .on_hover_text("Додати більші ромби знизу й показати комірець дугою")
                    .clicked()
                {
                    rows.push(Tier::new(size + 2, 0));
                    self.curved = true;
                }
            });
        }
        ui.collapsing("Розмір за зразком", |ui| {
            self.sizing.show(ui, &mut self.editor.draft)
        });
        if self.editor.previewing() && ui.button("Повернутися до малюнка").clicked()
        {
            self.editor.cancel_preview();
        }
        let extend = self.editor.can_extend();
        let action = if extend {
            "Додати до малюнка"
        } else {
            "Створити порожню сітку"
        };
        ui.label(
            RichText::new(if extend {
                "Наявні кольори збережуться"
            } else {
                "Нова сітка очистить малюнок"
            })
            .size(12.)
            .color(MUTED),
        );
        if ui
            .add_sized(
                [ui.available_width(), 36.],
                Button::new(bold(action, 14.).color(Color32::WHITE))
                    .fill(WINE)
                    .corner_radius(8.),
            )
            .clicked()
        {
            if extend {
                self.editor.extend();
            } else {
                self.editor.create();
            }
            self.fit();
        }
        ui.separator();

        ui.strong(format!(
            "Зафарбовано {} із {}",
            self.editor.colors().len(),
            self.editor.points().len()
        ));
        ui.small("Колесо — масштаб. Пробіл і перетягування — рух схеми.");
    }
}
