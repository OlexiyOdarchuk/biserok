mod rulers;
use super::Studio;
use super::{Tool, theme::WINE};
use crate::editor::resize::Action;
use crate::layout::Layout;
use crate::pattern::Grid;
use eframe::egui::*;
struct Bead<'a> {
    painter: &'a Painter,
    pos: Pos2,
    radius: f32,
    color: Option<Color32>,
    index: Option<usize>,
}
impl Bead<'_> {
    fn symbol(&self) -> bool {
        let (Some(i), Some(c)) = (self.index, self.color) else {
            return false;
        };
        if self.radius <= 7. {
            return false;
        }
        let ink = if c.intensity() > 0.55 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        self.painter.text(
            self.pos,
            Align2::CENTER_CENTER,
            char::from(b'A' + i as u8),
            FontId::proportional(self.radius.min(16.)),
            ink,
        );
        true
    }
    fn guide(&self, focused: bool, free: bool) {
        if self.color.is_none() && free && !focused {
            return;
        }
        let alpha = if focused { 1. } else { 0.25 };
        self.painter.circle(
            self.pos,
            self.radius,
            self.color
                .unwrap_or(Color32::TRANSPARENT)
                .gamma_multiply(alpha),
            Stroke::new(if focused { 1.6 } else { 0.7 }, WINE.gamma_multiply(alpha)),
        );
        if focused {
            self.symbol();
        }
    }
    fn inspect(&self, focused: bool, free: bool) {
        if let Some(color) = self.color {
            self.painter.circle(
                self.pos,
                self.radius,
                if focused {
                    color
                } else {
                    color.gamma_multiply(0.24)
                },
                Stroke::new(
                    if focused { 1.5 } else { 0.5 },
                    if focused { WINE } else { super::theme::MUTED },
                ),
            );
        } else if !free {
            self.painter
                .circle_stroke(self.pos, self.radius, Stroke::new(0.6, super::theme::LINE));
        }
    }
    fn draw(&self, symbols: bool) {
        self.painter.circle(
            self.pos,
            self.radius,
            self.color.unwrap_or(Color32::TRANSPARENT),
            Stroke::new(
                self.radius.min(0.9),
                Color32::from_black_alpha(if self.color.is_some() { 45 } else { 68 }),
            ),
        );
        if self.radius > 5. && self.color.is_some() && !(symbols && self.symbol()) {
            self.painter
                .circle_filled(self.pos, self.radius * 0.23, Color32::from_black_alpha(64));
            self.painter.circle_filled(
                self.pos - vec2(0.32, 0.43) * self.radius,
                self.radius * 0.16,
                Color32::from_white_alpha(94),
            );
        }
    }
}
impl Studio {
    pub(super) fn preview_action(&mut self) -> Action {
        if !self.editor.previewing() {
            self.preview = None;
            return Action::Replace;
        }
        if self
            .preview
            .as_ref()
            .is_none_or(|p| !p.current(&self.editor))
        {
            self.preview = Some(self.editor.resize_preview());
            self.fit();
        }
        self.preview.as_ref().map_or(Action::Replace, |p| p.action)
    }
    pub(super) fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }
    pub(super) fn zoom_by(&mut self, factor: f32, anchor: Vec2) {
        let next = (self.zoom * factor).clamp(0.25, 20.);
        self.pan = anchor + (self.pan - anchor) * (next / self.zoom);
        self.zoom = next;
    }
    pub(super) fn canvas(&mut self, ui: &mut Ui) {
        let palette = super::theme::swatches(&self.editor);
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        let reading = self.guide.active;
        let inspecting =
            self.tab == super::inspect::Tab::Links && !reading && !self.editor.previewing();
        let moving =
            inspecting || reading || self.tool == Tool::Pan || ui.input(|i| i.key_down(Key::Space));
        if response.hovered() {
            ui.ctx().set_cursor_icon(if moving {
                CursorIcon::Grab
            } else {
                CursorIcon::Crosshair
            });
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if let Some(pos) = response.hover_pos() {
                self.zoom_by((scroll * 0.004).exp(), pos - rect.center());
            }
        }
        if moving && response.dragged() {
            self.pan += response.drag_delta();
        }
        let preview = self.editor.previewing();
        let action = self.preview_action();
        let grid = &self.editor.draft;
        let (points, colors) = match &self.preview {
            Some(p) if preview => (&p.points, &p.colors),
            _ => (self.editor.points(), self.editor.colors()),
        };
        let layout = Layout::drawing(grid, self.curved, points);
        let (w, h) = layout.size();
        let size = vec2(w, h);
        let crop = matches!(action, Action::Crop { .. });
        let extension = action != Action::Replace;
        if preview {
            painter.text(
                rect.left_top() + vec2(10., 6.),
                Align2::LEFT_TOP,
                if crop {
                    "Перегляд · Обрізання сітки"
                } else if extension {
                    "Перегляд · Розширте сітку без втрати кольорів"
                } else {
                    "Перегляд · Створіть сітку для малювання"
                },
                FontId::proportional(13.),
                WINE,
            );
        }
        let axes = self.rulers && matches!(layout, Layout::Flat { .. });
        let margin = if axes { 50. } else { 32. };
        let step = ((rect.width() - margin) / (size.x + 1.5))
            .min((rect.height() - 32.) / (size.y + 1.5))
            .min(40.)
            * self.zoom;
        if reading && self.guide.follow {
            let column = self
                .guide
                .focus
                .as_ref()
                .map_or(grid.bounds().0 / 2, |cols| {
                    i32::midpoint(*cols.start(), *cols.end())
                });
            let (x, y) = layout.place((column, self.guide.index as i32));
            let offset = (vec2(x, y) - size / 2.) * step;
            let outside = |delta: f32, extent: f32| delta.abs() + step * 0.5 > extent / 2.;
            if outside(offset.y + self.pan.y, rect.height()) {
                self.pan.y = -offset.y;
            }
            if self.guide.focus.is_some() && outside(offset.x + self.pan.x, rect.width()) {
                self.pan.x = -offset.x;
            }
            self.guide.follow = false;
        }
        if inspecting && let Some(point) = self.report.as_mut().and_then(|r| r.take_focus()) {
            let (x, y) = layout.place(point);
            let offset = (vec2(x, y) - size / 2.) * step;
            if !rect
                .shrink(step + 10.)
                .contains(rect.center() + self.pan + offset)
            {
                self.pan = -offset;
            }
        }
        let origin = rect.center() + self.pan - size * step / 2.;
        if !reading {
            self.photo.underlay(
                &painter,
                Rect::from_center_size(rect.center() + self.pan, (size + Vec2::splat(1.)) * step),
            );
        }
        if axes && step > 0. {
            rulers::draw(&painter, grid, &layout, origin, step);
        }
        let radius = step
            * if matches!(grid, Grid::Tiers(..)) {
                0.48
            } else {
                0.39
            };
        let secondary = ui.input(|i| {
            i.pointer.secondary_down() || i.pointer.button_released(PointerButton::Secondary)
        });
        let erase = self.tool == Tool::Erase || (self.tool == Tool::Draw && secondary);
        let pointer = response.interact_pointer_pos().filter(|p| {
            rect.contains(*p)
                && !preview
                && !moving
                && (response.is_pointer_button_down_on()
                    || response.clicked()
                    || (erase && response.secondary_clicked()))
        });
        let mirrored = !inspecting
            && self.editor.mirror
            && !reading
            && !preview
            && matches!(self.tool, Tool::Draw | Tool::Erase);
        let axis = rect.center().x + self.pan.x;
        if mirrored {
            painter.vline(
                axis,
                rect.y_range(),
                Stroke::new(1., WINE.gamma_multiply(0.6)),
            );
        }
        let highlight = self.panels
            && self.tab == super::inspect::Tab::Materials
            && self.highlight_color
            && !preview;
        let mut strand = None;
        let mut target = None;
        let mut hits = Vec::new();
        let mut nearest_point = None;
        let mut picked = None;
        let mut nearest = f32::INFINITY;
        for &point in points {
            let (x, y) = layout.place(point);
            let pos = origin + vec2(x, y) * step;
            if !rect.expand(radius).contains(pos) {
                continue;
            }
            let index = colors.get(&point).copied();
            let color = if preview && !extension {
                Some(Color32::from_rgb(211, 170, 167))
            } else {
                index.and_then(|i| palette.get(i)).copied()
            };
            let bead = Bead {
                painter: &painter,
                pos,
                radius,
                color,
                index,
            };
            let free = matches!(grid, Grid::Free(..));
            let hovered = response
                .hover_pos()
                .is_some_and(|p| p.distance(pos) <= radius);
            if reading {
                if response.clicked() && hovered {
                    self.guide.index = point.1 as usize;
                    self.guide.focus = None;
                    ui.ctx().request_repaint();
                }
                bead.guide(
                    point.1 == self.guide.index as i32
                        && self
                            .guide
                            .focus
                            .as_ref()
                            .is_none_or(|cols| cols.contains(&point.0)),
                    free,
                );
                continue;
            }
            if inspecting && let Some(report) = &mut self.report {
                bead.inspect(report.contains(&point), free);
                if response.clicked() && hovered {
                    report.click(&self.editor, point);
                    ui.ctx().request_repaint();
                }
                continue;
            }
            if matches!(self.tool, Tool::Fill | Tool::Line)
                && matches!(grid, Grid::Tiers(..))
                && !moving
                && !preview
                && let Some(p) = response.hover_pos()
            {
                let distance = p.distance_sq(pos);
                if distance < nearest && distance <= radius * radius {
                    nearest = distance;
                    target = Some(point);
                }
            }
            if self.tool == Tool::Strand
                && !preview
                && !moving
                && response
                    .hover_pos()
                    .is_some_and(|p| p.distance(pos) <= radius)
                && self.editor.strand_end(point)
            {
                painter.circle_stroke(pos, radius + 2., Stroke::new(2., WINE));
                if response.clicked() {
                    strand = Some(point);
                }
            }
            if mirrored && hovered {
                painter.circle_stroke(pos, radius + 2., Stroke::new(2., WINE));
                if let Some(other) = self.editor.counterpart(point) {
                    let (x, y) = layout.place(other);
                    painter.circle_stroke(
                        origin + vec2(x, y) * step,
                        radius + 2.,
                        Stroke::new(2., WINE),
                    );
                }
            }
            if let Some(end) = pointer {
                let start = self.last.unwrap_or(end);
                let segment = end - start;
                let t =
                    ((pos - start).dot(segment) / segment.length_sq().max(0.0001)).clamp(0., 1.);
                if pos.distance(start + t * segment) <= radius {
                    if self.tool == Tool::Draw && pos.distance_sq(end) < nearest {
                        nearest_point = Some(point);
                        nearest = pos.distance_sq(end);
                    }
                    match self.tool {
                        Tool::Draw | Tool::Erase => hits.push(point),
                        Tool::Pick => picked = self.editor.colors().get(&point).copied(),
                        Tool::Line | Tool::Fill | Tool::Pan | Tool::Strand | Tool::Select => {}
                    }
                }
            }
            if highlight {
                bead.inspect(index == Some(self.color), free);
                continue;
            }
            let ghost = self
                .editor
                .hints()
                .first()
                .and_then(|h| h.colors.get(&point))
                .and_then(|&i| palette.get(i));
            if let Some(c) = ghost {
                painter.circle(
                    pos,
                    radius,
                    c.gamma_multiply(0.48),
                    Stroke::new(radius.min(1.1), WINE),
                );
                painter.circle_filled(pos, radius * 0.19, WINE);
                continue;
            }
            if !free || index.is_some() || hovered {
                bead.draw(self.symbols);
            }
        }
        if inspecting {
            if let Some(report) = &self.report {
                report.overlay(
                    &painter,
                    radius,
                    palette.get(self.color).copied().unwrap_or(WINE),
                    |p| {
                        let (x, y) = layout.place(p);
                        origin + vec2(x, y) * step
                    },
                );
            }
            return;
        }
        if reading {
            return;
        }
        if !preview
            && !moving
            && !matches!(grid, Grid::Tiers(..))
            && matches!(self.tool, Tool::Line | Tool::Fill)
            && let Some(pos) = response.hover_pos()
            && step > 0.
        {
            let delta = (pos - origin) / step;
            target = layout.cell(delta.x, delta.y).filter(|p| points.contains(p));
        }
        if self.tool == Tool::Line
            && let Some(start) = self.figures.anchor()
        {
            let (x, y) = layout.place(start);
            painter.circle_stroke(
                origin + vec2(x, y) * step,
                radius + 2.,
                Stroke::new(2., WINE),
            );
        }
        if let Some(p) = target {
            if self.tool == Tool::Line {
                let path = self.figures.preview(&self.editor, p);
                if let Some(color) = palette.get(self.color) {
                    let paint = |q| {
                        let (x, y) = layout.place(q);
                        painter.circle_filled(
                            origin + vec2(x, y) * step,
                            radius,
                            color.gamma_multiply(0.7),
                        );
                    };
                    for &q in path {
                        paint(q);
                        if let Some(other) = self.editor.counterpart(q) {
                            paint(other);
                        }
                    }
                }
                if response.clicked() {
                    hits = self.figures.click(&self.editor, p);
                    ui.ctx().request_repaint();
                }
            } else if response.clicked() {
                hits = crate::brush::region(&self.editor, p);
            }
        }
        if let Some(p) = strand {
            if self.trim {
                self.editor.remove_strand(p);
            } else {
                self.editor.add_strand(p, self.strand_count, self.color);
            }
            ui.ctx().request_repaint();
        }
        if self.tool == Tool::Select && !preview && !moving {
            self.selection_canvas(&response, &painter, &layout, origin, step, radius);
        }
        if !hits.is_empty() {
            let color = (!erase).then_some(self.color);
            self.editor.stroke(hits, color, nearest_point);
            ui.ctx().request_repaint();
        }
        if let Some(i) = picked {
            self.color = i;
            self.tool = Tool::Draw;
        }
        self.last = pointer;
        if !ui.input(|i| i.pointer.primary_down() || i.pointer.secondary_down()) {
            if self.editor.finish_stroke() {
                ui.ctx().request_repaint();
            }
            self.last = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::theme;
    #[test]
    fn right_drag_erases_one_stroke_and_letters_match_the_legend() -> Result<(), &'static str> {
        let mut s = Studio::new();
        s.editor.draft = Grid::Free(3, 1);
        s.editor.create();
        s.editor.stroke([(0, 0), (1, 0), (2, 0)], Some(2), None);
        s.editor.finish_stroke();
        s.symbols = true;
        s.editor.assist = false;
        let ctx = Context::default();
        theme::setup(&ctx);
        let frame = |s: &mut Studio, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| s.show(ui));
            output.textures_delta.clear();
            output
        };
        let out = frame(&mut s, vec![]);
        let centers: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Circle(c) if c.fill == theme::COLORS[2] && c.center.y < 600. => {
                    Some(c.center)
                }
                _ => None,
            })
            .collect();
        let a = *centers.first().ok_or("first bead")?;
        let b = *centers.last().ok_or("last bead")?;
        let event = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&mut s, vec![Event::PointerMoved(a), event(a, true)]);
        frame(&mut s, vec![Event::PointerMoved(b)]);
        frame(&mut s, vec![event(b, false)]);
        assert!(s.editor.colors().is_empty());
        s.undo();
        assert_eq!(s.editor.colors().len(), 3);
        assert!(s.tool == Tool::Draw);
        assert_eq!(
            out.shapes
                .iter()
                .filter(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="C"))
                .count(),
            3
        );
        Ok(())
    }
}
