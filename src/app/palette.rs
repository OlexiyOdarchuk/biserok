use super::{Studio, theme::swatches};
use crate::palette::{PALETTE, Swatch};
use eframe::egui::*;

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let raw = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}
fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub(super) struct Draft {
    index: usize,
    swatch: Swatch,
    hex: String,
    target: usize,
}
impl Studio {
    pub(super) fn edit_color(&mut self, index: usize) {
        if let Some(s) = self.editor.palette().0.get(index) {
            self.palette_edit = Some(Draft {
                index,
                swatch: s.clone(),
                hex: hex(s.rgb),
                target: index,
            });
        }
    }
    pub(super) fn color_dialog(&mut self, ctx: &Context) {
        let Some(d) = &mut self.palette_edit else {
            return;
        };
        let modal = Modal::new(Id::unique("edit-color")).show(ctx, |ui| {
            ui.set_width(340.);
            let count = self
                .editor
                .colors()
                .values()
                .filter(|&&i| i == d.index)
                .count();
            ui.heading(format!(
                "Колір {} · {count} шт.",
                char::from(b'A' + d.index as u8)
            ));
            ui.horizontal(|ui| {
                if ui.color_edit_button_srgb(&mut d.swatch.rgb).changed() {
                    d.hex = hex(d.swatch.rgb);
                }
                ui.label("HEX");
                if ui
                    .add(TextEdit::singleline(&mut d.hex).desired_width(100.))
                    .changed()
                    && let Some(rgb) = parse_hex(&d.hex)
                {
                    d.swatch.rgb = rgb
                }
                if ui.button("Стандартний").clicked()
                    && let Some(&rgb) = PALETTE.get(d.index)
                {
                    d.swatch.rgb = rgb;
                    d.hex = hex(rgb);
                    d.swatch.code.clear();
                }
            });
            ui.horizontal(|ui| {
                let mut changed = false;
                for (name, value) in ["R", "G", "B"].into_iter().zip(&mut d.swatch.rgb) {
                    ui.label(name);
                    if ui.add(DragValue::new(value).range(0..=255)).changed() {
                        changed = true;
                    }
                }
                if changed {
                    d.hex = hex(d.swatch.rgb);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Артикул");
                ui.add(
                    TextEdit::singleline(&mut d.swatch.code)
                        .char_limit(32)
                        .hint_text("Наприклад, 93170"),
                );
            });
            let valid = parse_hex(&d.hex).is_some() && d.swatch.valid();
            if !valid {
                ui.colored_label(
                    super::theme::WINE,
                    "Вкажіть шість цифр HEX, наприклад #A53062",
                );
            }
            if ui
                .add_enabled(valid, Button::new("Застосувати до палітри"))
                .clicked()
            {
                self.editor.set_swatch(d.index, d.swatch.clone());
                ui.close();
            }
            ui.separator();
            ui.label("Замінити всі бісерини цього кольору на");
            Grid::new("target-color").num_columns(8).show(ui, |ui| {
                for (i, c) in swatches(&self.editor).into_iter().enumerate() {
                    let ink = if c.intensity() > 0.55 {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    };
                    let text = RichText::new(char::from(b'A' + i as u8).to_string()).color(ink);
                    let button = Button::new(text).fill(c).stroke(Stroke::new(
                        if d.target == i { 3. } else { 0.5 },
                        super::theme::WINE,
                    ));
                    if ui.add_sized([32., 26.], button).clicked() {
                        d.target = i
                    }
                    if i % 8 == 7 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                let action = format!(
                    "Замінити {count} шт. на {}",
                    char::from(b'A' + d.target as u8)
                );
                if ui
                    .add_enabled(count > 0 && d.target != d.index, Button::new(action))
                    .clicked()
                {
                    self.editor.replace_color(d.index, d.target);
                    ui.close();
                }
                if ui.button("Закрити").clicked() {
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.palette_edit = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_rgb() {
        assert_eq!(parse_hex(" #0080ff "), Some([0, 128, 255]));
        assert_eq!(parse_hex("ABCdef"), Some([171, 205, 239]));
        for bad in ["##ffffff", "fff", "00ff00ff", "00ФФ", "+fffff"] {
            assert!(parse_hex(bad).is_none());
        }
    }
}
