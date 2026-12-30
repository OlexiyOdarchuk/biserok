use super::Studio;
use super::{
    ReleaseState, Tool,
    theme::{self, *},
};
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
                    ui.separator();
                    ui.label(match self.editor.draft {
                        Grid::Tiers(..) => "Силянка",
                        Grid::Loom(..) => "Гердан",
                    });
                    if ui.button("Скасувати").on_hover_text("Ctrl+Z").clicked() {
                        self.editor.undo();
                    }
                    if ui
                        .button("Повернути")
                        .on_hover_text("Ctrl+Y або Ctrl+Shift+Z")
                        .clicked()
                    {
                        self.editor.redo();
                    }
                    ui.toggle_value(&mut self.panels, "Панелі")
                        .on_hover_text("Tab");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.hyperlink_to(
                            format!("v{}", env!("CARGO_PKG_VERSION")),
                            "https://github.com/OlexiyOdarchuk/biserok/releases",
                        )
                        .on_hover_text(self.status.hint());
                        if matches!(self.status, ReleaseState::Ready(_)) {
                            ui.strong("Є оновлення").on_hover_text(self.status.hint());
                        }
                        ui.small(self.file_status());
                        if self.dirty() {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::splat(9.), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 3.5, WINE);
                            response.on_hover_text("Є незбережені зміни");
                        }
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
                    ui.label(bold("Палітра", 14.));
                    for (i, c) in COLORS.iter().enumerate() {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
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
                        if response.clicked() {
                            self.color = i;
                            self.tool = Tool::Draw;
                        }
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
                    ui.add_space(8.);
                    for (tool, label) in [
                        (Tool::Draw, "Олівець"),
                        (Tool::Erase, "Гумка"),
                        (Tool::Pick, "Піпетка"),
                        (Tool::Select, "Виділити"),
                        (Tool::Pan, "Рука"),
                    ] {
                        if theme::tool(ui, tool, self.tool == tool, label).clicked() {
                            self.tool = tool;
                        }
                    }
                    ui.separator();
                    ui.toggle_value(&mut self.editor.mirror, RichText::new("Дзеркало").size(12.))
                        .on_hover_text(
                            "Малюйте з одного боку осі — олівець і гумка повторять штрих з іншого.",
                        );
                    if ui
                        .toggle_value(&mut self.editor.assist, RichText::new("Підказки").size(12.))
                        .on_hover_text("Продовження візерунка та симетрія")
                        .changed()
                    {
                        self.editor.refresh();
                    }
                });
            Panel::right("sidebar")
                .exact_size(282.)
                .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(14))
                .show(ui, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.settings(ui));
                });
        }
    }
}
