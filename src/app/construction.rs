use super::theme::{MUTED, WINE, bold};
use super::{Studio, inspect::Tab};
use crate::editor::resize::Action;
use crate::pattern::{Grid, Tier};
use eframe::egui::{self, *};
#[derive(Default)]
pub(super) struct History {
    past: Vec<(Grid, bool)>,
    future: Vec<(Grid, bool)>,
    dragging: bool,
    revision: u64,
}
impl Studio {
    fn sync_construction_history(&mut self) {
        if self.construction.revision != self.editor.revision {
            self.construction = History {
                revision: self.editor.revision,
                ..History::default()
            };
        }
    }

    pub(super) fn change_construction(&mut self, grid: Grid, curved: bool) {
        self.sync_construction_history();
        if self.editor.draft != grid {
            if !self.construction.dragging {
                self.construction
                    .past
                    .push((self.editor.draft.clone(), self.curved));
            }
            self.construction.future.clear();
            self.editor.draft = grid;
        }
        self.curved = curved;
    }
    pub(super) fn history_buttons(&mut self) -> (bool, bool) {
        if let Some(route) = self.active_route() {
            return route.history();
        }
        self.sync_construction_history();
        let (undo, redo) = self.editor.history_buttons();
        (
            undo || self.editor.previewing() || !self.construction.past.is_empty(),
            (!self.editor.previewing() && redo) || !self.construction.future.is_empty(),
        )
    }
    pub(super) fn undo(&mut self) {
        if let Some(route) = self.active_route() {
            route.undo();
            return;
        }
        self.sync_construction_history();
        if let Some((grid, curve)) = self.construction.past.pop() {
            self.construction
                .future
                .push((self.editor.draft.clone(), self.curved));
            self.editor.draft = grid;
            self.curved = curve;
            self.fit();
        } else if self.editor.previewing() {
            self.editor.cancel_preview();
        } else {
            self.construction = History::default();
            self.editor.undo();
        }
    }
    pub(super) fn redo(&mut self) {
        if let Some(route) = self.active_route() {
            route.redo();
            return;
        }
        self.sync_construction_history();
        if let Some((grid, curve)) = self.construction.future.pop() {
            self.construction
                .past
                .push((self.editor.draft.clone(), self.curved));
            self.editor.draft = grid;
            self.curved = curve;
            self.fit();
        } else if !self.editor.previewing() {
            self.editor.redo();
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.selectable_value(&mut self.tab, Tab::Scheme, "Схема");
            ui.selectable_value(&mut self.tab, Tab::Materials, "Матеріали");
            if ui
                .selectable_value(&mut self.tab, Tab::Links, "Зв’язки")
                .clicked()
            {
                self.selection.cancel();
                self.figures.cancel();
                self.fit();
            }
        });
        ui.separator();
        if self.tab == Tab::Links {
            self.inspect_links(ui);
            return;
        }
        if self.tab == Tab::Materials {
            self.material_panel(ui);
            return;
        }
        let controls_height = if self.editor.previewing() { 128. } else { 64. };
        let height = (ui.available_height() - controls_height).max(60.);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), height),
            Layout::top_down(Align::Min),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("construction")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.parameters(ui));
            },
        );
        ui.separator();
        self.construction_actions(ui);
    }
    fn parameters(&mut self, ui: &mut Ui) {
        let mut draft = self.editor.draft.clone();
        let mut curved = self.curved;
        ui.add_space(4.);
        ui.label(bold("Конструкція", 17.));
        ui.horizontal(|ui| {
            if ui
                .selectable_label(matches!(draft, Grid::Tiers(..)), "Силянка")
                .clicked()
                && !matches!(draft, Grid::Tiers(..))
            {
                draft = Grid::Tiers(9, vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)]);
            }
            if ui
                .selectable_label(matches!(draft, Grid::Loom(..)), "Гердан")
                .clicked()
                && !matches!(draft, Grid::Loom(..))
            {
                draft = Grid::Loom(48, 18);
            }
            if ui
                .selectable_label(matches!(draft, Grid::Free(..)), "Вільна")
                .on_hover_text("Малюйте довільну форму без контуру ромбів")
                .clicked()
                && !matches!(draft, Grid::Free(..))
            {
                draft = Grid::Free(48, 32);
            }
        });
        egui::Grid::new("parameters").num_columns(2).show(ui, |ui| {
            let mut field = |name: &str, n: &mut i32, max, min| {
                ui.label(name);
                ui.add(DragValue::new(n).range(min..=max));
                ui.end_row();
            };
            match &mut draft {
                Grid::Tiers(w, tiers) => {
                    let (min, max) = Tier::neck_range(tiers);
                    field("Ромбів угорі", w, max, min);
                }
                Grid::Loom(w, h) | Grid::Free(w, h) => {
                    field("Стовпців", w, 300, 1);
                    field("Рядів", h, 300, 1);
                }
            }
        });
        {
            ui.horizontal(|ui| {
                ui.label("Вигляд");
                let flat = ui.selectable_value(&mut curved, false, "Прямо").changed();
                if flat
                    | ui.selectable_value(&mut curved, true, "Дуга")
                        .on_hover_text("Умовний вигляд комірця. Кількість бісеру не змінюється.")
                        .changed()
                {
                    self.fit();
                }
            });
        }
        let mesh = matches!(draft, Grid::Tiers(..));
        if ui
            .add_enabled(
                self.editor.can_grow_top() && draft == self.editor.draft,
                Button::new(if mesh {
                    "+ Ярус угорі"
                } else {
                    "+ Ряд угорі"
                }),
            )
            .on_hover_text("Зсунути малюнок униз, зберігши кольори й низки")
            .clicked()
            && self.editor.grow_top()
        {
            self.fit();
            return;
        }
        if matches!(draft, Grid::Free(..)) {
            ui.small("Наносьте бісерини довільно. Порожні місця видно лише під курсором.");
        }
        if let Grid::Tiers(neck, rows) = &mut draft {
            if let Some(top) = rows.first_mut() {
                ui.horizontal(|ui| {
                    ui.label("Розворот угорі");
                    ui.add(DragValue::new(&mut top.turn).range(0..=8))
                        .on_hover_text("Бісерини між верхніми вершинами. 0 вимикає розворот.");
                    if ui.small_button("2 шт.").clicked() {
                        top.turn = 2;
                    }
                });
            }
            if ui.button("Зразок   5×5  /  7×7  /  9×9").clicked() {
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
                remove_tier(rows, i, neck);
            }
            ui.horizontal(|ui| {
                let pairs = rows.last().map_or(0, |t| t.pairs);
                let size = rows.last().map_or(5, |t| t.size);
                if ui
                    .add_enabled(rows.len() < 12, Button::new("+ Ярус"))
                    .on_hover_text("Повторити розмір останнього ярусу")
                    .clicked()
                {
                    rows.push(Tier {
                        pairs,
                        ..Tier::new(size, 0)
                    });
                }
                if ui
                    .add_enabled(rows.len() < 12 && size < 19, Button::new("+ Ширший ярус"))
                    .on_hover_text("Додати більші ромби знизу без зміни вигляду")
                    .clicked()
                {
                    rows.push(Tier {
                        pairs,
                        ..Tier::new(size + 2, 0)
                    });
                }
            });
            if rows.len() > 1 {
                ui.collapsing("Ширина ярусів", |ui| {
                    ui.small(
                        "Додавайте й прибирайте ромби попарно. Центр силянки залишається на місці.",
                    );
                    for (i, tier) in rows.iter_mut().enumerate().skip(1) {
                        ui.horizontal(|ui| {
                            ui.label(format!("Ярус {}", i + 1));
                            let width = tier.width(*neck);
                            if ui.add_enabled(width > 2, Button::new("−2")).clicked() {
                                tier.pairs -= 1;
                            }
                            ui.strong(tier.width(*neck).to_string());
                            if ui.add_enabled(width <= 58, Button::new("+2")).clicked() {
                                tier.pairs += 1;
                            }
                            if ui.small_button("Як угорі").clicked() {
                                tier.pairs = 0;
                            }
                        });
                    }
                });
            }
        }
        ui.collapsing("Розмір за зразком", |ui| {
            self.sizing.show(ui, &mut draft)
        });
        let changed = draft != self.editor.draft;
        self.change_construction(draft, curved);
        self.construction.dragging =
            (changed || self.construction.dragging) && ui.input(|i| i.pointer.primary_down());
        if !self.editor.previewing() {
            if matches!(self.editor.grid(), Grid::Tiers(..)) {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.tool == super::Tool::Strand, "Низка вниз")
                        .clicked()
                    {
                        self.tool = super::Tool::Strand;
                        self.trim = false;
                    }
                    ui.small("Під однією бісериною");
                });
            }
            if ui
                .button("Очистити кольори")
                .on_hover_text("Залишити форму. Ctrl+Z поверне кольори")
                .clicked()
            {
                self.editor.clear_colors();
            }
        }
        ui.small("Колесо — масштаб. Пробіл і перетягування — рух схеми.");
    }
    fn construction_actions(&mut self, ui: &mut Ui) {
        if !self.editor.previewing() {
            let n = self.editor.colors().len();
            let total = self.editor.points().len();
            ui.horizontal(|ui| {
                ui.label(bold(&format!("{n} із {total}"), 14.));
                ui.small(format!("Вільно {}", total - n));
            });
            ui.add(
                ProgressBar::new(n as f32 / total.max(1) as f32)
                    .fill(WINE)
                    .desired_height(6.),
            );
            return;
        }
        if ui.button("Повернутися до малюнка").clicked() {
            self.editor.cancel_preview();
            self.construction = History::default();
            self.fit();
            return;
        }
        let choice = self.preview_action();
        let action = match choice {
            Action::Crop { .. } => "Обрізати сітку",
            Action::Extend => "Додати до малюнка",
            Action::Replace => "Створити за параметрами",
        };
        if let Action::Crop { lost } = choice {
            ui.colored_label(
                WINE,
                format!("Буде видалено {lost} зафарбованих бісерин. Ctrl+Z поверне їх."),
            );
        } else {
            ui.label(
                RichText::new(if choice == Action::Extend {
                    "Наявні кольори збережуться"
                } else {
                    "Нова сітка очистить малюнок"
                })
                .size(12.)
                .color(MUTED),
            );
        }
        if ui
            .add_sized(
                [ui.available_width(), 36.],
                Button::new(bold(action, 14.).color(Color32::WHITE))
                    .fill(WINE)
                    .corner_radius(8.),
            )
            .clicked()
        {
            let changed = match choice {
                Action::Extend => self.editor.extend(),
                Action::Crop { .. } => self.editor.crop(),
                Action::Replace => {
                    self.new_grid(None);
                    return;
                }
            };
            if changed {
                self.construction = History::default();
                crate::diagnostics::record("Змінено розмір конструкції");
            }
            self.fit();
        }
    }
}

fn remove_tier(rows: &mut Vec<Tier>, i: usize, neck: &mut i32) {
    if rows.len() <= 1 || i >= rows.len() {
        return;
    }
    let turn = rows.first().map_or(0, |t| t.turn);
    rows.remove(i);
    if let Some(t) = rows.first() {
        let offset = t.pairs;
        *neck = t.width(*neck);
        for tier in rows.iter_mut() {
            tier.pairs -= offset;
        }
    }
    if let Some(t) = rows.first_mut() {
        t.bridge = 0;
        t.turn = turn;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_buttons_follow_the_active_history() {
        let mut s = Studio::new();
        assert_eq!(s.history_buttons(), (false, false));
        s.change_construction(Grid::Loom(2, 2), false);
        assert_eq!(s.history_buttons(), (true, false));
        s.undo();
        assert_eq!(s.history_buttons(), (false, true));
        s.editor.accept();
        assert_eq!(s.history_buttons(), (true, false));
        s.undo();
        assert_eq!(s.history_buttons(), (false, true));
    }
    #[test]
    fn deleting_lower_tiers_keeps_the_top_turn() {
        let mut rows = vec![
            Tier {
                size: 5,
                pairs: 0,
                turn: 2,
                bridge: 0,
            },
            Tier::new(7, 3),
            Tier::new(9, 1),
        ];
        let mut neck = 3;
        remove_tier(&mut rows, 2, &mut neck);
        assert_eq!(rows.first().map(|r| r.turn), Some(2));
        remove_tier(&mut rows, 0, &mut neck);
        assert_eq!(rows.first().map(|r| (r.turn, r.bridge)), Some((2, 0)));
        remove_tier(&mut rows, 0, &mut neck);
        assert_eq!(rows.len(), 1);
    }
}
