use super::Studio;
use super::theme::{self, *};
use crate::{completion, pattern::Grid};
use eframe::egui::*;
impl Studio {
    pub(super) fn hint_bar(&mut self, ui: &mut Ui) {
        let compact = ui.available_width() < 530.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            if let Some(h) = self.editor.hints().first() {
                use completion::Kind;
                let title = match h.kind {
                    Kind::Right => "Повтор вправо",
                    Kind::Left => "Повтор вліво",
                    Kind::Down => "Повтор вниз",
                    Kind::Up => "Повтор вгору",
                    Kind::Mirror => "Симетрія",
                };
                ui.label(
                    bold(
                        &format!("{title}  +{}", h.colors.len()),
                        if compact { 12. } else { 14. },
                    )
                    .color(DARK),
                );
                if ui
                    .add(
                        Button::new(
                            RichText::new(if compact {
                                "Tab"
                            } else {
                                "Прийняти  Tab"
                            })
                            .color(Color32::WHITE),
                        )
                        .fill(WINE),
                    )
                    .on_hover_text("Зафарбувати підсвічені бісерини")
                    .clicked()
                {
                    self.editor.accept();
                } else if self.editor.hints().len() > 1
                    && ui
                        .button("Інша")
                        .on_hover_text("Змінити підказку")
                        .clicked()
                {
                    self.editor.cycle_hint();
                } else if ui.button("Esc").on_hover_text("Сховати підказку").clicked()
                {
                    self.editor.dismiss();
                }
            } else {
                if ui
                    .button("Підказати")
                    .on_hover_text("Ctrl+Пробіл")
                    .clicked()
                {
                    self.editor.refresh();
                }
                ui.label(
                    RichText::new(if compact {
                        "Повторіть фрагмент двічі"
                    } else {
                        "Намалюйте два повтори або половину орнаменту"
                    })
                    .size(12.)
                    .color(MUTED),
                );
            }
        });
    }
    fn tool_panel(&mut self, ui: &mut Ui) {
        let compact = ui.available_height() < 570.;
        if compact {
            ui.spacing_mut().item_spacing.y = 2.;
            ui.spacing_mut().interact_size.y = 25.;
        }
        ScrollArea::vertical().show(ui, |ui| {
            if !compact {
                ui.add_space(8.);
            }
            for (tool, key, label, hint) in super::shortcuts::TOOLS {
                if !tool.available(self.editor.grid()) {
                    continue;
                }
                let selected = self.tool == tool && self.tab != super::inspect::Tab::Links;
                let button = if compact {
                    ui.add_sized(
                        [ui.available_width(), 25.],
                        Button::selectable(selected, RichText::new(label).size(12.)),
                    )
                } else {
                    theme::tool(ui, tool, selected, label)
                };
                if button
                    .on_hover_text(format!("{} · {hint}", key.name()))
                    .clicked()
                {
                    self.choose_tool(tool);
                }
            }
            ui.separator();
            ui.toggle_value(&mut self.editor.mirror, RichText::new("Дзеркало").size(12.))
                .on_hover_text(
                    "Малюйте з одного боку осі — олівець і гумка повторять штрих з іншого.",
                );
            ui.toggle_value(&mut self.symbols, RichText::new("Літери").size(12.))
                .on_hover_text(
                    "F2 · Літери з легенди PDF на бісеринах. Для дрібних бісерин збільште масштаб.",
                );
            if ui
                .toggle_value(&mut self.editor.assist, RichText::new("Підказки").size(12.))
                .on_hover_text("Продовження візерунка та симетрія")
                .changed()
            {
                self.editor.refresh();
            }
        });
    }
    pub(super) fn panels(&mut self, ui: &mut Ui) {
        Panel::top("header")
            .exact_size(60.)
            .frame(
                Frame::NONE
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.image((logo.id(), Vec2::splat(34.)));
                    }
                    ui.label(bold("БісерОК", 20.).color(DARK));
                    self.file_menu(ui);
                    if ui.available_width() > 730. {
                        ui.toggle_value(&mut self.photo.open, "Фото");
                    }
                    if ui
                        .add_enabled(!self.editor.previewing(), Button::new("По рядах"))
                        .on_hover_text("Читання без редагування · F6")
                        .clicked()
                    {
                        self.start_guide();
                        ui.ctx().request_repaint();
                    }
                    if ui.available_width() > 495.
                        && ui
                            .toggle_value(&mut self.curved, "Дуга")
                            .on_hover_text("F4 · Підняти краї схеми")
                            .changed()
                    {
                        self.fit();
                    }
                    ui.separator();
                    if ui.available_width() > 590. {
                        ui.label(match self.editor.draft {
                            Grid::Tiers(..) => "Силянка",
                            Grid::Free(..) => "Вільна",
                            Grid::Loom(..) => "Гердан",
                        });
                    }
                    let (undo, redo) = self.history_buttons();
                    if ui
                        .add_enabled(undo, Button::new("Скасувати"))
                        .on_hover_text("Ctrl+Z")
                        .clicked()
                    {
                        self.undo();
                    }
                    if ui
                        .add_enabled(redo, Button::new("Повернути"))
                        .on_hover_text("Ctrl+Y або Ctrl+Shift+Z")
                        .clicked()
                    {
                        self.redo();
                    }
                    ui.toggle_value(&mut self.panels, "Панелі")
                        .on_hover_text("Tab");
                    if ui.available_width() > 340.
                        && ui
                            .button("Довідка")
                            .on_hover_text("F1 · Інструменти та клавіші")
                            .clicked()
                    {
                        self.help_open = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.hyperlink_to(
                            format!("v{}", env!("CARGO_PKG_VERSION")),
                            "https://github.com/OlexiyOdarchuk/biserok/releases",
                        )
                        .on_hover_text(self.status.hint());
                        if self.status.ready()
                            && self.status.later
                            && ui
                                .button("Оновити")
                                .on_hover_text(self.status.hint())
                                .clicked()
                        {
                            self.status.later = false;
                        }
                        if self.dirty() {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::splat(9.), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 3.5, WINE);
                            response.on_hover_text("Є незбережені зміни");
                        }
                        let name = self.file_status();
                        ui.add(Label::new(RichText::new(&name).small()).truncate())
                            .on_hover_text(name);
                    });
                });
            });
        Panel::bottom("palette")
            .exact_size(64.)
            .frame(
                Frame::NONE
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.menu_button(
                        bold(&format!("Палітра · {}", self.editor.palette().0.len()), 14.),
                        |ui| {
                            ui.label("Оберіть колір");
                            palette_grid(ui, self);
                            if ui
                                .add_enabled(
                                    !self.editor.previewing(),
                                    Button::new("Редагувати колір…"),
                                )
                                .clicked()
                            {
                                self.edit_color(self.color);
                                ui.close();
                            }
                        },
                    );
                    let slots = 8;
                    let first = self.color / slots * slots;
                    for (i, c) in swatches(&self.editor)
                        .iter()
                        .enumerate()
                        .skip(first)
                        .take(slots)
                    {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
                        let response = response.on_hover_text(format!(
                            "{}   #{:02X}{:02X}{:02X}",
                            char::from(b'A' + i as u8),
                            c.r(),
                            c.g(),
                            c.b()
                        ));
                        let p = ui.painter();
                        p.circle(
                            rect.center(),
                            12.,
                            *c,
                            Stroke::new(1., Color32::from_black_alpha(40)),
                        );
                        p.circle_filled(rect.center(), 3., Color32::from_black_alpha(56));
                        p.circle_filled(
                            rect.center() - vec2(4., 5.),
                            2.,
                            Color32::from_white_alpha(100),
                        );
                        if self.color == i || response.hovered() {
                            p.circle_stroke(rect.center(), 16., Stroke::new(2., WINE));
                        }
                        if response.secondary_clicked() && !self.editor.previewing() {
                            self.edit_color(i);
                        }
                        if response.clicked() {
                            self.choose_color(i);
                        }
                    }
                    if ui.available_width() > 365.
                        && ui
                            .add_enabled(!self.editor.previewing(), Button::new("Змінити колір"))
                            .on_hover_text("RGB, HEX, артикул та заміна · права кнопка на кольорі")
                            .clicked()
                    {
                        self.edit_color(self.color);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Підігнати").clicked() {
                            self.fit();
                        }
                        if ui.button("+").clicked() {
                            self.zoom_by(1.2, Vec2::ZERO);
                        }
                        ui.monospace(format!("{:.0}%", self.zoom * 100.));
                        if ui.button("−").clicked() {
                            self.zoom_by(1. / 1.2, Vec2::ZERO);
                        }
                    });
                });
            });
        if self.panels {
            Panel::left("tools")
                .exact_size(96.)
                .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(8))
                .show(ui, |ui| {
                    self.tool_panel(ui);
                });
            Panel::right("sidebar")
                .exact_size(282.)
                .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(14))
                .show(ui, |ui| {
                    self.settings(ui);
                });
        }
    }
}

fn palette_grid(ui: &mut Ui, studio: &mut Studio) {
    eframe::egui::Grid::new("all-colors")
        .num_columns(4)
        .spacing([6., 6.])
        .show(ui, |ui| {
            for (i, &c) in swatches(&studio.editor).iter().enumerate() {
                let text = char::from(b'A' + i as u8).to_string();
                let ink = if c.intensity() > 0.55 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                let button = Button::new(RichText::new(text).strong().color(ink))
                    .fill(c)
                    .stroke(Stroke::new(
                        if studio.color == i { 2.5 } else { 0.5 },
                        if studio.color == i { WINE } else { MUTED },
                    ));
                if ui
                    .add_sized([46., 31.], button)
                    .on_hover_text(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))
                    .clicked()
                {
                    studio.choose_color(i);
                    ui.close();
                }
                if i % 4 == 3 {
                    ui.end_row();
                }
            }
        });
}
