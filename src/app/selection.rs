pub(super) mod library;
use super::{Studio, Tool, theme::WINE};
use crate::{
    editor::Editor,
    layout::Layout,
    motif::{Conflict, Motif},
    pattern::{Grid, Point},
};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Selection {
    selected: Option<Motif>,
    clipboard: Option<Motif>,
    placement: Option<Placement>,
    start: Option<(Pos2, bool)>,
    pub(super) revision: u64,
}
struct Placement {
    motif: Motif,
    moving: bool,
    copies: u16,
    stamp: bool,
    grab: Option<Point>,
}
impl Placement {
    fn drag(motif: Motif, (x, y): Point) -> Self {
        let grab = motif
            .source()
            .first_key_value()
            .map(|(&(a, b), _)| (x - a, y - b));
        Self {
            motif,
            moving: true,
            copies: 1,
            stamp: false,
            grab,
        }
    }
    fn target(&self, (x, y): Point) -> Point {
        let (dx, dy) = self.grab.unwrap_or_default();
        (x - dx, y - dy)
    }
}
impl Selection {
    pub(super) fn cancel(&mut self) {
        self.selected = None;
        self.placement = None;
        self.start = None;
    }
    fn commit(&mut self, editor: &mut Editor, edit: &crate::motif::Fragment) {
        editor.apply_fragment(edit);
        if self
            .placement
            .as_ref()
            .is_some_and(|p| p.stamp && !p.moving)
        {
            self.selected = None;
            self.revision = editor.revision;
        } else {
            self.cancel();
        }
    }
    fn select(&mut self, editor: &Editor, points: impl IntoIterator<Item = Point>, toggle: bool) {
        self.selected = match &self.selected {
            Some(m) if toggle => m.toggled(editor, points),
            _ => Motif::capture(editor, points),
        };
    }
    fn stage(&mut self, motif: Motif, moving: bool) {
        self.placement = Some(Placement {
            motif,
            moving,
            copies: 1,
            stamp: false,
            grab: None,
        });
        self.start = None;
    }
}
impl Studio {
    fn copy_selection(&mut self, ctx: &Context, cut: bool) {
        if let Some(m) = self.selection.selected.clone() {
            let mut text = String::from("БісерОК\tx\ty\n");
            for (&(x, y), &c) in m.source() {
                text.push_str(&format!("{}\t{x}\t{y}\n", char::from(b'A' + c as u8)));
            }
            ctx.copy_text(text);
            if cut {
                self.editor.apply_fragment(&m.cut());
                self.selection.cancel();
            }
            self.selection.clipboard = Some(m);
        }
    }
    fn paste_selection(&mut self) {
        if let Some(m) = self.selection.clipboard.clone() {
            self.tool = Tool::Select;
            self.selection.stage(m, false);
            self.selection.revision = self.editor.revision;
        }
    }
    pub(super) fn selection_keys(&mut self, ui: &Ui) {
        if self.editor.previewing() || self.files.print_open {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A)) {
            self.choose_tool(Tool::Select);
            self.selection.cancel();
            self.selection.selected =
                Motif::capture(&self.editor, self.editor.colors().keys().copied());
            self.selection.revision = self.editor.revision;
            return;
        }
        let event = |f: fn(&Event) -> bool| ui.input(|i| i.events.iter().any(f));
        if event(|e| matches!(e,Event::Paste(s) if s.starts_with("БісерОК\tx\ty")))
            || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::V))
        {
            self.paste_selection();
        }
        if self.tool != Tool::Select || self.selection.placement.is_some() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D))
            && let Some(m) = self.selection.selected.clone()
        {
            self.selection.stage(m, false);
            return;
        }
        if event(|e| matches!(e, Event::Copy))
            || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::C))
        {
            self.copy_selection(ui.ctx(), false);
        }
        if event(|e| matches!(e, Event::Cut))
            || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::X))
        {
            self.copy_selection(ui.ctx(), true);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
            && let Some(m) = self.selection.selected.take()
        {
            self.editor.apply_fragment(&m.cut());
            self.selection.cancel();
        }
    }
    pub(super) fn selection_bar(&mut self, ui: &mut Ui) {
        self.editor.dismiss();
        ui.horizontal_wrapped(|ui| {
            if let Some(p) = &mut self.selection.placement {
                ui.label(if p.moving {
                    "Перенести"
                } else {
                    "Вставити"
                });
                if !p.moving {
                    ui.checkbox(&mut p.stamp, "Штамп")
                        .on_hover_text("Вставляти мотив кожним кліком до Esc");
                }
                if ui.button("Ліво / право").clicked() {
                    p.motif.reflect();
                }
                if ui.button("Верх / низ").clicked() {
                    p.motif.flip_vertical();
                }
                if ui
                    .button(if !matches!(self.editor.grid(), Grid::Tiers(..)) {
                        "Поворот 90°"
                    } else {
                        "Поворот 180°"
                    })
                    .clicked()
                {
                    p.motif.rotate();
                }
                ui.label("Копій");
                ui.add(DragValue::new(&mut p.copies).range(1..=60));
                if p.copies > 1 {
                    ui.selectable_value(&mut p.motif.down, false, "Вправо");
                    ui.selectable_value(&mut p.motif.down, true, "Вниз");
                }
                if ui.button("Скасувати").clicked() {
                    self.selection.placement = None;
                }
            } else {
                if ui.button("Мої мотиви…").clicked() {
                    self.open_library();
                }
                if let Some(m) = &self.selection.selected {
                    ui.label(format!("Виділено {}", m.source().len()));
                    if ui.button("Копіювати").on_hover_text("Ctrl+C").clicked() {
                        self.copy_selection(ui.ctx(), false);
                    }
                    if ui.button("Вирізати").on_hover_text("Ctrl+X").clicked() {
                        self.copy_selection(ui.ctx(), true);
                    }
                    if ui.button("Дублювати").on_hover_text("Ctrl+D").clicked()
                        && let Some(m) = self.selection.selected.clone()
                    {
                        self.selection.stage(m, false);
                    }
                    if ui.button("Перенести").clicked()
                        && let Some(m) = self.selection.selected.clone()
                    {
                        self.selection.stage(m, true);
                    }
                } else {
                    ui.small("Обведіть мотив · Shift змінює виділення · Ctrl+A вибирає все");
                }
                if self.selection.clipboard.is_some()
                    && ui.button("Вставити").on_hover_text("Ctrl+V").clicked()
                {
                    self.paste_selection();
                }
            }
        });
    }
    pub(super) fn selection_canvas(
        &mut self,
        response: &Response,
        painter: &Painter,
        layout: &Layout,
        origin: Pos2,
        step: f32,
        radius: f32,
    ) {
        let screen = |p| {
            let (x, y) = layout.place(p);
            origin + vec2(x, y) * step
        };
        let near = |pos: Pos2| {
            self.editor
                .points()
                .iter()
                .copied()
                .filter_map(|p| {
                    let d = screen(p).distance_sq(pos);
                    (d <= radius.max(4.).powi(2)).then_some((d, p))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, p)| p)
        };
        let toggle = response.ctx.input(|i| i.modifiers.shift);
        let sel = &mut self.selection;
        if let Some(m) = &sel.selected {
            for &p in m.source().keys() {
                let pos = screen(p);
                if response.rect.contains(pos) {
                    painter.circle_stroke(pos, radius + 1., Stroke::new(3., Color32::WHITE));
                    painter.circle_stroke(pos, radius + 1., Stroke::new(1.5, WINE));
                }
            }
        }
        if sel.placement.is_none()
            && response.drag_started()
            && let Some(start) = response.ctx.input(|i| i.pointer.press_origin())
        {
            if !toggle
                && let Some(m) = &sel.selected
                && let Some(grab) = near(start).filter(|p| m.source().contains_key(p))
            {
                sel.placement = Some(Placement::drag(m.clone(), grab));
            } else {
                sel.start = Some((start, toggle));
                if !toggle {
                    sel.selected = None;
                }
            }
        }
        let Some(pos) = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .filter(|p| response.rect.contains(*p))
        else {
            if response.drag_stopped() {
                sel.start = None;
                if sel.placement.as_ref().is_some_and(|p| p.grab.is_some()) {
                    sel.placement = None;
                }
            }
            return;
        };
        if let Some(stage) = &sel.placement {
            let commit = if stage.grab.is_some() {
                response.drag_stopped()
            } else {
                response.clicked()
            };
            let plan = near(pos).ok_or(Conflict::Outside).and_then(|p| {
                stage
                    .motif
                    .place(&self.editor, stage.target(p), stage.moving, stage.copies)
            });
            match plan {
                Ok(edit) => {
                    let palette = super::theme::swatches(&self.editor);
                    for (&p, &i) in &edit.insert {
                        if let Some(color) = palette.get(i) {
                            painter.circle(
                                screen(p),
                                radius,
                                color.gamma_multiply(0.65),
                                Stroke::new(1.5, WINE),
                            );
                        }
                    }
                    if commit {
                        sel.commit(&mut self.editor, &edit);
                        response.ctx.request_repaint();
                    }
                }
                Err(c) => {
                    let msg = match c {
                        Conflict::Outside => "Сумістіть мотив із сіткою",
                        Conflict::Occupied => "Тут уже є інший колір",
                        Conflict::Grid => "Інший тип сітки",
                        Conflict::Changed => "Виділіть мотив знову",
                    };
                    painter.text(
                        response.rect.left_top() + vec2(8., 5.),
                        Align2::LEFT_TOP,
                        msg,
                        FontId::proportional(13.),
                        WINE,
                    );
                    if commit && stage.grab.is_some() {
                        sel.placement = None;
                    }
                }
            }
        } else if let Some((start, toggle)) = sel.start {
            let rect = Rect::from_two_pos(start, pos);
            painter.rect_stroke(rect, 0., Stroke::new(1.5, WINE), StrokeKind::Inside);
            if response.drag_stopped() {
                sel.select(
                    &self.editor,
                    self.editor
                        .colors()
                        .keys()
                        .copied()
                        .filter(|&p| rect.contains(screen(p))),
                    toggle,
                );
                sel.start = None;
                response.ctx.request_repaint();
            }
        } else if response.clicked() {
            sel.select(&self.editor, near(pos), toggle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn select_all_duplicate_stamp_and_escape() -> Result<(), Conflict> {
        let mut s = Studio::new();
        s.editor.draft = Grid::Free(6, 2);
        s.editor.create();
        s.editor.stroke([(0, 0), (1, 0)], Some(2), None);
        s.editor.finish_stroke();
        let ctx = Context::default();
        crate::app::theme::setup(&ctx);
        let press = |s: &mut Studio, key, modifiers| {
            let events = [true, false].map(|pressed| Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            });
            crate::app::tests::frame(&ctx, s, events.into(), vec![]);
        };
        press(&mut s, Key::A, Modifiers::COMMAND);
        assert!(s.tool == Tool::Select);
        assert_eq!(
            s.selection.selected.as_ref().map(|m| m.source().len()),
            Some(2)
        );
        press(&mut s, Key::D, Modifiers::COMMAND);
        for target in [(2, 0), (4, 0)] {
            let stage = s.selection.placement.as_mut().ok_or(Conflict::Changed)?;
            stage.stamp = true;
            let edit = stage.motif.place(&s.editor, target, false, 1)?;
            s.selection.commit(&mut s.editor, &edit);
            crate::app::tests::frame(&ctx, &mut s, vec![], vec![]);
        }
        assert_eq!(s.editor.colors().len(), 6);
        assert!(s.selection.placement.is_some());
        press(&mut s, Key::Escape, Modifiers::NONE);
        assert!(s.selection.placement.is_none());
        s.undo();
        assert_eq!(s.editor.colors().len(), 4);
        Ok(())
    }
    #[test]
    fn drag_from_second_bead_keeps_grab_offset() -> Result<(), Conflict> {
        let mut app = Studio::new();
        app.editor.draft = Grid::Loom(6, 1);
        app.editor.create();
        app.editor.stroke([(0, 0), (1, 0)], Some(2), None);
        app.editor.finish_stroke();
        let m = Motif::capture(&app.editor, [(0, 0), (1, 0)]).ok_or(Conflict::Outside)?;
        let p = Placement::drag(m, (1, 0));
        assert_eq!(p.target((4, 0)), (3, 0));
        Ok(())
    }
    #[test]
    fn cut_paste_and_undo_with_canvas_events() -> Result<(), Conflict> {
        let mut app = Studio::new();
        app.editor.draft = Grid::Loom(4, 1);
        app.editor.create();
        app.editor.stroke([(0, 0), (1, 0)], Some(4), None);
        app.editor.finish_stroke();
        app.tool = Tool::Select;
        let ctx = Context::default();
        super::super::theme::setup(&ctx);
        let frame = |app: &mut Studio, events| {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    events,
                    ..Default::default()
                },
                |ui| app.show(ui),
            );
            out.textures_delta.clear();
            out
        };
        let _ = frame(&mut app, vec![]);
        let frame0 = frame(&mut app, vec![]);
        let first = frame0
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Circle(c)
                    if c.fill == crate::app::theme::COLORS[4]
                        && c.radius > 10.
                        && c.center.y < 580. =>
                {
                    Some(c.center)
                }
                _ => None,
            })
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .ok_or(Conflict::Outside)?;
        let press = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        let start = first - vec2(10., 10.);
        let end = first + vec2(50., 10.);
        let _ = frame(
            &mut app,
            vec![Event::PointerMoved(start), press(start, true)],
        );
        let _ = frame(&mut app, vec![Event::PointerMoved(end)]);
        let _ = frame(&mut app, vec![press(end, false)]);
        assert_eq!(
            app.selection.selected.as_ref().map(|m| m.source().len()),
            Some(2)
        );
        let _ = frame(&mut app, vec![Event::Cut]);
        assert!(app.editor.colors().is_empty());
        let _ = frame(&mut app, vec![Event::Paste("БісерОК\tx\ty\n".into())]);
        let target = first + vec2(80., 0.);
        let _ = frame(
            &mut app,
            vec![Event::PointerMoved(target), press(target, true)],
        );
        let _ = frame(&mut app, vec![press(target, false)]);
        assert_eq!(app.editor.colors().get(&(3, 0)), Some(&4));
        app.editor.undo();
        app.editor.undo();
        assert_eq!(app.editor.colors().get(&(0, 0)), Some(&4));
        Ok(())
    }
}
