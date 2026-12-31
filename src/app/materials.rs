use super::{
    Studio,
    theme::{self, LINE, WINE},
};
use crate::materials::{counts, list, reserved};
use eframe::egui::*;

fn matches_color(query: &str, label: &str, article: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    if q.len() == 1 && q.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return label.starts_with(&q.to_ascii_uppercase());
    }
    label.contains(&q.to_ascii_uppercase()) || article.to_lowercase().contains(&q.to_lowercase())
}
impl Studio {
    pub(super) fn material_panel(&mut self, ui: &mut Ui) {
        let amounts = counts(&self.editor);
        let used = amounts.iter().filter(|&&n| n > 0).count();
        let painted = self.editor.colors().len();
        ui.label(theme::bold(
            &format!("{painted} бісерин · {used} кольорів"),
            16.,
        ));
        ui.horizontal(|ui| {
            ui.label("Запас");
            ui.add(DragValue::new(&mut self.reserve).range(0..=100).suffix("%"));
            let total: usize = amounts.iter().map(|&n| reserved(n, self.reserve)).sum();
            ui.strong(format!("Разом {total} шт."));
        });
        if ui
            .add_enabled(painted > 0, Button::new("Скопіювати список"))
            .on_hover_text("Таблиця з кодами та кількістю кожного кольору")
            .clicked()
        {
            ui.ctx().copy_text(list(&self.editor, self.reserve));
            self.copied_until = Some(ui.input(|i| i.time) + 2.);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(2));
        }
        if self
            .copied_until
            .is_some_and(|end| ui.input(|i| i.time) < end)
        {
            ui.colored_label(WINE, "Скопійовано");
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_unused, "Усі 24");
            ui.checkbox(&mut self.highlight_color, "Виділити колір")
                .on_hover_text("Приглушити інші кольори на полотні, поки відкриті матеріали");
        });
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.material_query)
                    .hint_text("Артикул, літера або HEX")
                    .desired_width(198.)
                    .char_limit(32),
            );
            if ui.button("×").on_hover_text("Очистити пошук").clicked() {
                self.material_query.clear();
            }
        });
        ui.separator();
        ui.small("Колір             На схему   Із запасом");
        ScrollArea::vertical().id_salt("materials").show(ui, |ui| {
            let mut shown = 0;
            for (i, (c, n)) in theme::swatches(&self.editor)
                .into_iter()
                .zip(amounts)
                .enumerate()
            {
                if n == 0 && !self.show_unused {
                    continue;
                }
                let letter = char::from(b'A' + i as u8);
                let code = format!("{letter} #{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                let Some(swatch) = self.editor.palette().0.get(i) else {
                    continue;
                };
                if !matches_color(&self.material_query, &code, &swatch.code) {
                    continue;
                }
                shown += 1;
                ui.horizontal(|ui| {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.), Sense::click());
                    ui.painter()
                        .circle(rect.center(), 9., c, Stroke::new(1., LINE));
                    let select = ui.selectable_label(
                        self.color == i,
                        RichText::new(code).monospace().size(12.),
                    );
                    if select.clicked() || response.clicked() {
                        self.choose_color(i);
                    }
                    ui.add_sized([35., 20.], Label::new(n.to_string()));
                    ui.add_sized(
                        [35., 20.],
                        Label::new(reserved(n, self.reserve).to_string()),
                    );
                    if ui
                        .add_enabled(!self.editor.previewing(), Button::new("…"))
                        .on_hover_text("Колір, артикул і заміна")
                        .clicked()
                    {
                        self.edit_color(i);
                    }
                });
                if let Some(s) = self.editor.palette().0.get(i)
                    && !s.code.is_empty()
                {
                    ui.small(&s.code);
                }
            }
            if shown == 0 && !self.material_query.trim().is_empty() {
                ui.small("Збігів немає. Спробуйте «Усі 24».");
            } else if used == 0 && !self.show_unused {
                ui.label("Зафарбуйте першу бісерину, щоб побачити витрати.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_matches_article_letter_and_hex_without_changing_counts() {
        for query in ["", "B", "  b ", "#DE3F35", "de3f", "Черв", "321"] {
            assert!(matches_color(query, "B #DE3F35", "червоний 321"));
        }
        assert!(!matches_color("зел", "B #DE3F35", "червоний 321"));
        assert!(!matches_color("D", "B #DE3F35", "червоний 321"));
    }
}
