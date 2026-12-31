use super::{Studio, Tool};
use eframe::egui::*;

use crate::pattern::Grid as Pattern;

pub(super) const TOOLS: [(Tool, Key, &str, &str); 8] = [
    (
        Tool::Draw,
        Key::B,
        "Олівець",
        "Малювати. Права кнопка стирає",
    ),
    (
        Tool::Line,
        Key::L,
        "Лінія",
        "Лінія або фігура за двома точками",
    ),
    (
        Tool::Fill,
        Key::G,
        "Заливка",
        "Заповнити суміжні місця того самого кольору",
    ),
    (Tool::Erase, Key::E, "Гумка", "Стерти колір, зберегти місце"),
    (Tool::Pick, Key::I, "Піпетка", "Взяти колір бісерини"),
    (
        Tool::Select,
        Key::V,
        "Виділити",
        "Виділити й перенести мотив",
    ),
    (
        Tool::Strand,
        Key::S,
        "Низка",
        "Додати бісерини під нижнім краєм",
    ),
    (
        Tool::Pan,
        Key::H,
        "Рука",
        "Пересувати схему. Також можна тримати пробіл",
    ),
];
impl Tool {
    pub(super) fn available(self, grid: &Pattern) -> bool {
        match self {
            Tool::Strand => matches!(grid, Pattern::Tiers(..)),
            _ => true,
        }
    }
}
impl Studio {
    pub(super) fn help(&mut self, ctx: &Context) {
        if self.guide.active || self.palette_edit.is_some() || self.files.print_open {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.help_open = !self.help_open;
        }
        if !self.help_open {
            return;
        }
        let modal=Modal::new(Id::unique("help")).show(ctx,|ui|{
            ui.set_width(490.);
            ui.horizontal(|ui|{
                ui.heading("Як працювати зі схемою");
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button("Закрити").clicked(){ui.close();}
                });
            });
            ScrollArea::vertical().max_height((ctx.content_rect().height()-120.).max(180.)).show(ui,|ui|{
                ui.label("Почніть із «Файл → Нова схема». Виберіть розміри праворуч, перегляньте результат і застосуйте зміни.");
                ui.separator();
                ui.strong("Інструменти поточної схеми");
                Grid::new("tool-keys").spacing([12.,6.]).show(ui,|ui|{
                    for (tool,key,name,hint) in TOOLS{
                        if tool.available(self.editor.grid()){
                            ui.monospace(key.name());ui.strong(name);ui.label(hint);ui.end_row();
                        }
                    }
                });
                ui.separator();
                ui.strong("Корисні клавіші");
                Grid::new("other-keys").spacing([12.,6.]).show(ui,|ui|{
                    for (key,what) in [
                        ("1–8","Вибрати видимий колір"),
                        ("Права кнопка","На кольорі відкриває RGB, HEX та артикул"),
                        ("0","Вмістити схему у вікно"),
                        ("M","Віддзеркалення штрихів"),
                        ("F2","Літери палітри на великих бісеринах"),
                        ("F3","Нумерація та сітка на прямій схемі"),
                        ("F4","Перемкнути між прямою схемою та дугою"),
                        ("F7 / F8","У режимі F6 поставити закладку / повернутися"),
                        ("Пробіл у F6","Наступна група, Backspace повертає назад"),
                        ("F6","Вгору й униз — ряди, вліво й вправо — групи"),
                        ("Ctrl+Пробіл","Показати підказку для орнаменту"),
                        ("Tab","Прийняти підказку або перемкнути панелі"),
                        ("Esc","Закрити або скасувати поточну дію"),
                        ("Ctrl+Z / Ctrl+Y","Скасувати або повернути зміну"),
                        ("Ctrl+A / Ctrl+D","Виділити все / дублювати мотив"),
                        ("Shift + миша","Додати або прибрати частину виділення"),
                        ("Ctrl+C / X / V","Копіювати, вирізати або вставити мотив"),
                        ("Ctrl+O / Ctrl+S","Відкрити або зберегти схему"),
                        ("Ctrl+Shift+S","Зберегти копію"),
                        ("Ctrl+P","Друк через PDF із легендою"),
                    ]{ui.monospace(key);ui.label(what);ui.end_row();}
                });
                ui.separator();
                ui.small("Колесо миші змінює масштаб біля курсора. Перетягніть фото у вікно для змальовування. Список для закупівлі є у вкладці «Матеріали».");
            });
        });
        if modal.should_close() {
            self.help_open = false;
        }
    }

    pub(super) fn choose_tool(&mut self, tool: Tool) {
        if !tool.available(self.editor.grid()) {
            return;
        }
        if self.tab == super::inspect::Tab::Links {
            self.tab = Default::default();
        }
        if self.tool != tool {
            self.selection.cancel();
            self.last = None;
            self.figures.cancel();
        }
        self.tool = tool;
    }
    pub(super) fn choose_color(&mut self, index: usize) {
        if self.editor.palette().0.get(index).is_none() {
            return;
        }
        self.color = index;
        self.trim = false;
        if self.tab != super::inspect::Tab::Links
            && !matches!(self.tool, Tool::Strand | Tool::Line | Tool::Fill)
        {
            self.choose_tool(Tool::Draw);
        }
    }
    pub(super) fn shortcuts(&mut self, ui: &Ui) {
        if self.editor.previewing() || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        let Some(key) = ui.input(|i| {
            i.events.iter().find_map(|event| match event {
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } if modifiers.is_none() => Some(physical_key.unwrap_or(*key)),
                _ => None,
            })
        }) else {
            return;
        };
        if self.weave_key(key) {
            return;
        }
        if let Some(&(tool, _, _, _)) = TOOLS.iter().find(|(_, shortcut, _, _)| *shortcut == key) {
            self.choose_tool(tool);
        }
        let digits = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
        ];
        if let Some(slot) = digits.iter().position(|&k| k == key) {
            self.choose_color(self.color / 8 * 8 + slot);
        }
        match key {
            Key::M => self.editor.mirror = !self.editor.mirror,
            Key::Num0 => self.fit(),
            Key::F2 => self.symbols = !self.symbols,
            Key::F3 => self.rulers = !self.rulers,
            Key::F4 => {
                self.curved = !self.curved;
                self.fit();
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Grid;

    #[test]
    fn tools_respect_grid_modifiers_and_current_palette_bank() {
        let mut s = Studio::new();
        let ctx = Context::default();
        super::super::theme::setup(&ctx);
        let key = |s: &mut Studio, key, modifiers| {
            let events = [true, false].map(|pressed| Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            });
            let mut out = ctx.run_ui(
                RawInput {
                    events: events.into(),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
                    ..Default::default()
                },
                |ui| s.show(ui),
            );
            out.textures_delta.clear();
        };
        key(&mut s, Key::F3, Modifiers::NONE);
        assert!(s.rulers && !s.dirty());
        key(&mut s, Key::F3, Modifiers::NONE);
        assert!(!s.rulers);
        key(&mut s, Key::F1, Modifiers::NONE);
        assert!(s.help_open);
        key(&mut s, Key::E, Modifiers::NONE);
        assert!(s.tool == Tool::Draw);
        key(&mut s, Key::Escape, Modifiers::NONE);
        assert!(!s.help_open);
        key(&mut s, Key::E, Modifiers::NONE);
        assert!(s.tool == Tool::Erase);
        key(&mut s, Key::L, Modifiers::NONE);
        assert!(s.tool == Tool::Line);
        key(&mut s, Key::G, Modifiers::COMMAND);
        assert!(s.tool == Tool::Line);
        s.color = 17;
        key(&mut s, Key::Num8, Modifiers::NONE);
        assert_eq!(s.color, 23);
        assert!(s.tool == Tool::Line);
        s.editor.draft = Grid::Free(2, 2);
        s.editor.create();
        key(&mut s, Key::L, Modifiers::NONE);
        assert!(s.tool == Tool::Line);
        key(&mut s, Key::Num2, Modifiers::NONE);
        assert_eq!(s.color, 17);
        assert!(s.tool == Tool::Line);
        key(&mut s, Key::M, Modifiers::NONE);
        assert!(s.editor.mirror);
    }
}
