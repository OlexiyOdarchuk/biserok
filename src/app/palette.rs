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
    from_photo: bool,
}
impl Studio {
    pub(super) fn sample_color(&mut self, rgb: [u8; 3]) {
        if self.editor.previewing() {
            return;
        }
        let palette = &self.editor.palette().0;
        if let Some(i) = palette.iter().position(|s| s.rgb == rgb) {
            self.choose_color(i);
            return;
        }
        let counts = crate::materials::counts(&self.editor);
        let index = palette
            .iter()
            .zip(counts)
            .zip(PALETTE)
            .position(|((s, n), preset)| n == 0 && s.code.is_empty() && s.rgb == preset)
            .unwrap_or(self.color);
        self.palette_edit = Some(Draft {
            index,
            swatch: Swatch {
                rgb,
                code: String::new(),
            },
            hex: hex(rgb),
            target: index,
            from_photo: true,
        });
    }

    pub(super) fn edit_color(&mut self, index: usize) {
        if let Some(s) = self.editor.palette().0.get(index) {
            self.palette_edit = Some(Draft {
                index,
                swatch: s.clone(),
                hex: hex(s.rgb),
                target: index,
                from_photo: false,
            });
        }
    }
    pub(super) fn color_dialog(&mut self, ctx: &Context) {
        let Some(d) = &mut self.palette_edit else {
            return;
        };
        let mut select = None;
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
            if d.from_photo {
                let preset = PALETTE.get(d.index);
                let previous = self.editor.palette().0.get(d.index);
                if count > 0 || previous.is_some_and(|s| !s.code.is_empty() || Some(&s.rgb) != preset) {
                    ui.colored_label(
                        super::theme::WINE,
                        "Вільних стандартних кольорів немає. Заміна змінить вибраний колір і його артикул.",
                    );
                } else {
                    ui.small("Колір із фото · невикористана позиція палітри");
                }
            }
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
                if d.from_photo{select=Some(d.index);}
                ui.close();
            }
            if d.from_photo{if ui.button("Скасувати").clicked(){ui.close();} return;}
            ui.separator();
            ui.label("Оберіть другий колір для заміни або обміну");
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
                if ui
                    .add_enabled(d.target != d.index && count > 0, Button::new("Обміняти"))
                    .on_hover_text("Поміняти два кольори на схемі місцями, зберігши артикули")
                    .clicked()
                {
                    self.editor.swap_colors(d.index,d.target);
                    ui.close();
                }
                if ui.button("Закрити").clicked() {
                    ui.close();
                }
            });
        });
        if let Some(i) = select {
            self.choose_color(i);
        }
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

#[cfg(test)]
mod sampling {
    use super::*;
    #[test]
    fn a_photo_never_overwrites_a_custom_or_used_slot_silently() {
        let mut s = Studio::new();
        s.editor.set_swatch(
            3,
            Swatch {
                rgb: [1, 2, 3],
                code: "Ч1".into(),
            },
        );
        let rev = s.editor.revision;
        s.sample_color([11, 22, 33]);
        let d = s.palette_edit.as_ref();
        assert_eq!(d.map(|d| d.index), Some(4));
        assert_eq!(d.map(|d| d.swatch.rgb), Some([11, 22, 33]));
        assert_eq!(s.editor.revision, rev);
        s.palette_edit = None;
        s.sample_color([1, 2, 3]);
        assert_eq!(s.color, 3);
        assert!(s.palette_edit.is_none());
    }
}
