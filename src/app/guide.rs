//! Local reading guide with optional persistent bookmarks. A horizontal row is not a thread route.
pub(super) mod bookmarks;
use super::{Studio, theme};
use crate::rows::{Order, Rows, Run};
use eframe::egui::*;
#[derive(Default)]
pub(super) struct Guide {
    pub active: bool,
    pub index: usize,
    rows: Rows,
    pub order: Order,
    pub follow: bool,
    pub focus: Option<std::ops::RangeInclusive<i32>>,
    opened: bool,
    saved_view: (f32, Vec2),
}
#[derive(Clone, Copy)]
enum Command {
    Mark,
    Recall,
    Forget,
    Step(bool),
}

impl Guide {
    fn position(&self) -> bookmarks::Position {
        bookmarks::Position {
            row: self.index,
            reverse: self.order.reverse,
            alternate: self.order.alternate,
            focus: self.focus.clone(),
        }
    }
    fn restore(&mut self, p: &bookmarks::Position) {
        if p.row >= self.rows.len() {
            return;
        }
        self.index = p.row;
        self.order.reverse = p.reverse;
        self.order.alternate = p.alternate;
        self.focus = p.focus.clone().filter(|range| {
            self.rows
                .at(p.row, false)
                .iter()
                .any(|r| r.columns == *range)
        });
        self.follow = true;
    }
    // Unlike left/right, a reading step continues on the next nonempty row.
    fn step(&mut self, forward: bool) {
        let mut index = self.index;
        loop {
            let right = self.order.right(index);
            let runs = self.rows.at(index, right);
            let current = (index == self.index)
                .then(|| {
                    runs.iter()
                        .position(|r| Some(&r.columns) == self.focus.as_ref())
                })
                .flatten();
            let candidate = match (forward, current) {
                (true, None) => runs.first(),
                (false, None) => runs.last(),
                (true, Some(n)) => runs.get(n + 1),
                (false, Some(n)) => n.checked_sub(1).and_then(|i| runs.get(i)),
            };
            if let Some(run) = candidate {
                self.index = index;
                self.focus = Some(run.columns.clone());
                self.follow = true;
                return;
            }
            if forward && index + 1 < self.rows.len() {
                index += 1;
            } else if !forward && index > 0 {
                index -= 1;
            } else {
                return;
            }
        }
    }
}
impl Studio {
    pub(super) fn start_guide(&mut self) {
        if self.editor.previewing() {
            return;
        }
        self.editor.finish_stroke();
        self.selection.cancel();
        self.figures.cancel();
        self.last = None;
        let clean = !self.dirty();
        let guide = &mut self.guide;
        guide.saved_view = (self.zoom, self.pan);
        guide.rows = Rows::new(&self.editor);
        guide.index = guide.index.min(guide.rows.len().saturating_sub(1));
        guide.active = true;
        if clean
            && !guide.opened
            && let Some(mark) = self.files.bookmarks.current()
        {
            guide.restore(mark);
        } else {
            guide.restore(&guide.position());
        }
        guide.opened = true;
        guide.follow = true;
        self.fit();
    }
    pub(super) fn read_rows(&mut self, ui: &mut Ui) {
        let clean = !self.dirty() && self.files.path.is_some();
        let book = &mut self.files.bookmarks;
        let enabled = clean && book.available();
        let mut command = None;
        let guide = &mut self.guide;
        let mut close = false;
        let mut advance = None;
        let mut fit = false;
        let max = guide.rows.len().saturating_sub(1);
        let mut index = guide.index;
        if !self.files.print_open && !ui.ctx().egui_wants_keyboard_input() {
            ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    index = index.saturating_sub(1);
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    index = (index + 1).min(max);
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                    advance = Some(true);
                } else if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                    advance = Some(false);
                }
                if i.consume_key(Modifiers::NONE, Key::Space) {
                    command = Some(Command::Step(true));
                } else if i.consume_key(Modifiers::NONE, Key::Backspace) {
                    command = Some(Command::Step(false));
                } else if enabled && i.consume_key(Modifiers::NONE, Key::F7) {
                    command = Some(Command::Mark);
                } else if enabled && i.consume_key(Modifiers::NONE, Key::F8) {
                    command = Some(Command::Recall);
                }
                close = i.consume_key(Modifiers::NONE, Key::Escape)
                    || i.consume_key(Modifiers::NONE, Key::F6);
            });
        }
        Panel::top("row-navigation")
            .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    close |= ui.button("До редактора").on_hover_text("Esc").clicked();
                    ui.separator();
                    if ui
                        .add_enabled(index > 0, Button::new("Назад"))
                        .on_hover_text("Стрілка вгору")
                        .clicked()
                    {
                        index = index.saturating_sub(1);
                    }
                    ui.strong("Ряд");
                    let mut number = index + 1;
                    if ui
                        .add(DragValue::new(&mut number).range(1..=max + 1))
                        .changed()
                    {
                        index = number.saturating_sub(1);
                    }
                    ui.label(format!("із {}", max + 1));
                    if ui
                        .add_enabled(
                            index < max,
                            Button::new(RichText::new("Далі").color(Color32::WHITE))
                                .fill(theme::WINE),
                        )
                        .on_hover_text("Стрілка вниз")
                        .clicked()
                    {
                        index = (index + 1).min(max);
                    }
                    ui.separator();
                    ui.selectable_value(&mut guide.order.reverse, false, "Зліва");
                    ui.selectable_value(&mut guide.order.reverse, true, "Справа");
                    ui.checkbox(&mut guide.order.alternate, "Чергувати")
                        .on_hover_text("Змінювати напрям читання на парних рядах");
                    fit = ui.button("Підігнати").clicked();
                    let title = book.current().filter(|_| enabled).map_or_else(
                        || "Закладка".to_owned(),
                        |p| format!("Закладка · {}", p.row.saturating_add(1)),
                    );
                    ui.menu_button(title, |ui| {
                        if !clean {
                            ui.label("Збережіть схему через Ctrl+S, щоб поставити закладку.");
                        } else if !enabled {
                            ui.label("Закладки недоступні в цьому вікні.");
                        } else {
                            let marked = book.current().is_some();
                            if ui
                                .button(if marked {
                                    "Оновити закладку    F7"
                                } else {
                                    "Поставити закладку    F7"
                                })
                                .clicked()
                            {
                                command = Some(Command::Mark);
                                ui.close();
                            }
                            if marked && ui.button("Повернутися    F8").clicked() {
                                command = Some(Command::Recall);
                                ui.close();
                            }
                            if marked && ui.button("Видалити закладку").clicked() {
                                command = Some(Command::Forget);
                                ui.close();
                            }
                        }
                    });
                    if ui
                        .button("Наступна група")
                        .on_hover_text("Пробіл · назад — Backspace")
                        .clicked()
                    {
                        command = Some(Command::Step(true));
                    }
                });
                ui.add(
                    ProgressBar::new((index + 1) as f32 / (max + 1) as f32)
                        .fill(theme::WINE)
                        .desired_width(ui.available_width())
                        .desired_height(5.),
                );
            });
        if index != guide.index {
            guide.focus = None;
            guide.follow = true;
        }
        guide.index = index;
        if let Some(action) = command {
            let result = match action {
                Command::Step(forward) => {
                    guide.step(forward);
                    Ok(())
                }
                Command::Mark => book.update(Some(guide.position())),
                Command::Forget => book.update(None),
                Command::Recall => {
                    if let Some(mark) = book.current() {
                        guide.restore(mark);
                    }
                    Ok(())
                }
            };
            if let Err(err) = result {
                super::files::error(err);
            }
            index = guide.index;
            ui.ctx().request_repaint();
        }
        let right = guide.order.right(index);
        let runs = guide.rows.at(index, right);
        if let Some(forward) = advance {
            let current = runs
                .iter()
                .position(|r| guide.focus.as_ref() == Some(&r.columns));
            let last = runs.len().saturating_sub(1);
            let next = if forward {
                current.map_or(0, |n| (n + 1).min(last))
            } else {
                current.map_or(last, |n| n.saturating_sub(1))
            };
            guide.focus = runs.get(next).map(|r| r.columns.clone());
            guide.follow = true;
        }
        let palette = theme::swatches(&self.editor);
        Panel::bottom("row-colors")
            .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(12))
            .show(ui, |ui| {
                let total: usize = runs.iter().map(|r| r.count).sum();
                let used: usize = runs
                    .iter()
                    .filter(|r| r.color.is_some())
                    .map(|r| r.count)
                    .sum();
                ui.horizontal_wrapped(|ui| {
                    ui.strong(if right {
                        "Справа наліво"
                    } else {
                        "Зліва направо"
                    });
                    ui.label(format!("Бісерин {used} · порожніх {}", total - used));
                    if ui.button("Копіювати ряд").clicked() {
                        let text = runs.iter().map(Run::label).collect::<Vec<_>>().join("  ");
                        ui.ctx().copy_text(format!("Ряд {}   {text}", index + 1));
                    }
                    if ui
                        .button("Копіювати всі")
                        .on_hover_text("Скопіювати таблицю з усіма рядами та напрямами")
                        .clicked()
                    {
                        ui.ctx().copy_text(guide.rows.table(guide.order));
                    }
                    if ui
                        .selectable_label(guide.focus.is_none(), "Весь ряд")
                        .on_hover_text("Клацніть групу або гортайте групи стрілками вліво й вправо")
                        .clicked()
                    {
                        guide.focus = None;
                    }
                    if let Some(n) = runs
                        .iter()
                        .position(|r| guide.focus.as_ref() == Some(&r.columns))
                    {
                        ui.strong(format!("Група {} із {}", n + 1, runs.len()));
                    } else {
                        ui.small("Хід нитки залежить від техніки.");
                    }
                });
                ScrollArea::horizontal()
                    .id_salt(("row", index, right))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for run in &runs {
                                let swatch = run.color.and_then(|i| palette.get(i));
                                let c = swatch.copied().unwrap_or(theme::PAPER);
                                let ink = if c.intensity() > 0.55 {
                                    Color32::BLACK
                                } else {
                                    Color32::WHITE
                                };
                                let name = run.color.map_or_else(
                                    || "Пропуск".to_owned(),
                                    |i| char::from(b'A' + i as u8).to_string(),
                                );
                                let text = format!("{name} × {}", run.count);
                                let selected = guide.focus.as_ref() == Some(&run.columns);
                                let item = ui.add(
                                    Button::new(theme::bold(&text, 17.).color(ink))
                                        .fill(c)
                                        .stroke(if selected {
                                            Stroke::new(3., ink)
                                        } else {
                                            Stroke::new(1., theme::LINE)
                                        })
                                        .min_size(vec2(64., 37.)),
                                );
                                if selected && (advance.is_some() || guide.follow) {
                                    item.scroll_to_me(Some(Align::Center));
                                }
                                if item.clicked() {
                                    guide.focus = (!selected).then(|| run.columns.clone());
                                    guide.follow = true;
                                }
                                if let Some(s) =
                                    run.color.and_then(|i| self.editor.palette().0.get(i))
                                {
                                    item.on_hover_text(format!(
                                        "#{:02X}{:02X}{:02X}  {}",
                                        c.r(),
                                        c.g(),
                                        c.b(),
                                        s.code
                                    ));
                                }
                            }
                        });
                    });
            });
        if fit {
            self.fit();
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::PAPER))
            .show(ui, |ui| self.canvas(ui));
        if close {
            self.guide.active = false;
            self.guide.rows = Rows::default();
            (self.zoom, self.pan) = self.guide.saved_view;
            ui.ctx().request_repaint();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_group_crosses_rows_in_the_displayed_direction_and_stops_at_edges() {
        let mut s = Studio::new();
        s.editor.draft = crate::pattern::Grid::Loom(3, 2);
        s.editor.create();
        s.editor.stroke([(0, 0), (0, 1)], Some(2), None);
        s.start_guide();
        let g = &mut s.guide;
        g.order.alternate = true;
        for (row, focus) in [(0, 0..=0), (0, 1..=2), (1, 1..=2), (1, 0..=0), (1, 0..=0)] {
            g.step(true);
            assert_eq!((g.index, g.focus.clone()), (row, Some(focus)));
        }
        g.step(false);
        g.step(false);
        assert_eq!((g.index, g.focus.clone()), (0, Some(1..=2)));
        g.step(false);
        g.step(false);
        assert_eq!((g.index, g.focus.clone()), (0, Some(0..=0)));
    }
    #[test]
    fn saved_bookmark_restores_group_and_direction_without_touching_project() -> std::io::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Візерунок.biser");
        let local = dir.path().join("positions.json");
        let mut s = Studio::new();
        std::fs::write(
            &path,
            crate::project::Project::capture(&s.editor, &s.sizing, false).encode()?,
        )?;
        let before = std::fs::read(&path)?;
        s.files.bookmarks = bookmarks::Bookmarks::open(local.clone())?;
        s.open_path(path.clone());
        s.start_guide();
        s.guide.order.reverse = true;
        s.guide.order.alternate = true;
        s.guide.index = 3;
        s.guide.step(true);
        let mark = s.guide.position();
        let ctx = Context::default();
        theme::setup(&ctx);
        let press = |s: &mut Studio, key| {
            let events = [true, false].map(|pressed| Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            crate::app::tests::frame(&ctx, s, events.into(), vec![]);
        };
        press(&mut s, Key::F7);
        press(&mut s, Key::ArrowDown);
        press(&mut s, Key::F8);
        assert_eq!(s.guide.position(), mark);
        assert!(!s.dirty());
        let mut reopened = Studio::new();
        reopened.files.bookmarks = bookmarks::Bookmarks::open(local)?;
        reopened.open_path(path.clone());
        reopened.start_guide();
        assert_eq!(reopened.guide.position(), mark);
        assert_eq!(std::fs::read(path)?, before);
        Ok(())
    }
    #[test]
    fn fitted_rows_never_push_the_drawing_out_of_view() {
        let mut s = Studio::new();
        let ctx = Context::default();
        theme::setup(&ctx);
        s.start_guide();
        for index in [0, 9, 24] {
            s.guide.index = index;
            s.guide.follow = true;
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 460.))),
                    ..Default::default()
                },
                |ui| s.show(ui),
            );
            out.textures_delta.clear();
            assert_eq!(s.pan, Vec2::ZERO);
        }
    }
    #[test]
    fn guide_shortcuts_do_not_edit_and_resume_at_the_last_row() {
        let mut studio = Studio::new();
        studio.editor.draft = crate::pattern::Grid::Loom(4, 3);
        studio.editor.create();
        studio.editor.stroke([(1, 1)], Some(4), None);
        studio.editor.finish_stroke();
        let revision = studio.editor.revision;
        let ctx = Context::default();
        theme::setup(&ctx);
        let press = |s: &mut Studio, key, modifiers| {
            let events = [true, false].map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 500.))),
                    events: events.into(),
                    ..Default::default()
                },
                |ui| s.show(ui),
            );
            output.textures_delta.clear();
        };
        press(&mut studio, Key::F6, Modifiers::NONE);
        assert!(studio.guide.active);
        press(&mut studio, Key::ArrowDown, Modifiers::NONE);
        press(&mut studio, Key::ArrowRight, Modifiers::NONE);
        assert_eq!(studio.guide.focus, Some(0..=0));
        press(&mut studio, Key::ArrowRight, Modifiers::NONE);
        assert_eq!(studio.guide.focus, Some(1..=1));
        press(&mut studio, Key::ArrowRight, Modifiers::NONE);
        press(&mut studio, Key::ArrowRight, Modifiers::NONE);
        assert_eq!(studio.guide.focus, Some(2..=3));
        press(&mut studio, Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(studio.guide.focus, Some(1..=1));
        press(&mut studio, Key::ArrowUp, Modifiers::NONE);
        assert_eq!(studio.guide.index, 0);
        assert_eq!(studio.guide.focus, None);
        for _ in 0..4 {
            press(&mut studio, Key::ArrowDown, Modifiers::NONE);
        }
        assert_eq!(studio.guide.index, 2);
        press(&mut studio, Key::Z, Modifiers::COMMAND);
        assert_eq!(studio.editor.revision, revision);
        press(&mut studio, Key::Escape, Modifiers::NONE);
        assert!(!studio.guide.active);
        press(&mut studio, Key::F6, Modifiers::NONE);
        assert_eq!(studio.guide.index, 2);
    }
}
