use super::Studio;
use super::{Tool, theme::WINE};
use crate::editor::resize::Action;
use crate::layout::Layout;
use crate::pattern::Grid;
use eframe::egui::*;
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
        let step = ((rect.width() - 32.) / (size.x + 1.5))
            .min((rect.height() - 32.) / (size.y + 1.5))
            .min(40.)
            * self.zoom;
        if reading && self.guide.follow {
            let (_, y) = layout.place((grid.bounds().0 / 2, self.guide.index as i32));
            let offset = (y - size.y / 2.) * step;
            if (offset + self.pan.y).abs() > rect.height() * 0.4 {
                self.pan.y = -offset;
            }
            self.guide.follow = false;
        }
        let origin = rect.center() + self.pan - size * step / 2.;
        if !reading {
            self.photo.underlay(
                &painter,
                Rect::from_center_size(rect.center() + self.pan, (size + Vec2::splat(1.)) * step),
            );
        }
        let radius = step
            * if matches!(grid, Grid::Tiers(..)) {
                0.48
            } else {
                0.39
            };
        let pointer = response.interact_pointer_pos().filter(|p| {
            rect.contains(*p)
                && !preview
                && !moving
                && (response.is_pointer_button_down_on() || response.clicked())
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
        let mut strand = None;
        let mut fill = None;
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
            if reading {
                let focused = point.1 == self.guide.index as i32;
                let color = colors.get(&point).and_then(|&i| palette.get(i)).copied();
                if response.clicked()
                    && response
                        .hover_pos()
                        .is_some_and(|p| p.distance(pos) <= radius)
                {
                    self.guide.index = point.1 as usize;
                    ui.ctx().request_repaint();
                }
                if color.is_none() && matches!(grid, Grid::Free(..)) && !focused {
                    continue;
                }
                let alpha = if focused { 1. } else { 0.25 };
                painter.circle(
                    pos,
                    radius,
                    color.unwrap_or(Color32::TRANSPARENT).gamma_multiply(alpha),
                    Stroke::new(if focused { 1.6 } else { 0.7 }, WINE.gamma_multiply(alpha)),
                );
                if focused
                    && radius > 7.
                    && let Some(&i) = colors.get(&point)
                {
                    let ink = if color.is_some_and(|c| c.intensity() > 0.55) {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    };
                    painter.text(
                        pos,
                        Align2::CENTER_CENTER,
                        char::from(b'A' + i as u8),
                        FontId::proportional(radius.min(16.)),
                        ink,
                    );
                }
                continue;
            }
            if inspecting && let Some(report) = &mut self.report {
                if let Some(color) = colors.get(&point).and_then(|&i| palette.get(i)) {
                    let focused = report.contains(&point);
                    painter.circle(
                        pos,
                        radius,
                        if focused {
                            *color
                        } else {
                            color.gamma_multiply(0.24)
                        },
                        Stroke::new(
                            if focused { 1.5 } else { 0.5 },
                            if focused { WINE } else { super::theme::MUTED },
                        ),
                    );
                    if response.clicked()
                        && response
                            .hover_pos()
                            .is_some_and(|p| p.distance(pos) <= radius)
                    {
                        report.click(&self.editor, point);
                        ui.ctx().request_repaint();
                    }
                } else if !matches!(grid, Grid::Free(..)) {
                    painter.circle_stroke(pos, radius, Stroke::new(0.6, super::theme::LINE));
                }
                continue;
            }
            if self.tool == Tool::Fill
                && matches!(grid, Grid::Tiers(..))
                && !moving
                && !preview
                && response.clicked()
                && let Some(p) = response.hover_pos()
            {
                let distance = p.distance_sq(pos);
                if distance < nearest && distance <= radius * radius {
                    nearest = distance;
                    fill = Some(point);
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
            if mirrored
                && response
                    .hover_pos()
                    .is_some_and(|p| p.distance(pos) <= radius)
            {
                for center in [pos, pos2(2. * axis - pos.x, pos.y)] {
                    painter.circle_stroke(center, radius + 2., Stroke::new(2., WINE));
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
            if matches!(grid, Grid::Free(..))
                && !colors.contains_key(&point)
                && !response
                    .hover_pos()
                    .is_some_and(|p| p.distance(pos) <= radius)
            {
                continue;
            }
            let color = if preview && !extension {
                Some(Color32::from_rgb(211, 170, 167))
            } else {
                colors.get(&point).and_then(|&i| palette.get(i)).copied()
            };
            painter.circle(
                pos,
                radius,
                color.unwrap_or(Color32::TRANSPARENT),
                Stroke::new(
                    radius.min(0.9),
                    Color32::from_black_alpha(if color.is_some() { 45 } else { 68 }),
                ),
            );
            if radius > 5. && color.is_some() {
                painter.circle_filled(pos, radius * 0.23, Color32::from_black_alpha(64));
                painter.circle_filled(
                    pos - vec2(0.32, 0.43) * radius,
                    radius * 0.16,
                    Color32::from_white_alpha(94),
                );
            }
        }
        if inspecting {
            if let Some(report) = &self.report {
                report.overlay(&painter, radius, |p| {
                    let (x, y) = layout.place(p);
                    origin + vec2(x, y) * step
                });
            }
            return;
        }
        if reading {
            return;
        }
        if let Some(p) = fill {
            hits = crate::brush::region(&self.editor, p);
        }
        if !preview
            && !moving
            && !matches!(grid, Grid::Tiers(..))
            && matches!(self.tool, Tool::Line | Tool::Fill)
            && let Some(pos) = response.hover_pos()
            && step > 0.
        {
            let delta = (pos - origin) / step;
            let p = (
                delta.x.round() as i32,
                (delta.y
                    / if matches!(grid, Grid::Loom(..)) {
                        0.82
                    } else {
                        1.
                    })
                .round() as i32,
            );
            if points.contains(&p) {
                if self.tool == Tool::Line {
                    let path = crate::brush::line(self.line_start.unwrap_or(p), p);
                    if let Some(color) = palette.get(self.color) {
                        for &q in &path {
                            let (x, y) = layout.place(q);
                            painter.circle_filled(
                                origin + vec2(x, y) * step,
                                radius,
                                color.gamma_multiply(0.7),
                            );
                        }
                    }
                    if response.clicked() {
                        if self.line_start.take().is_some() {
                            hits = path;
                        } else {
                            self.line_start = Some(p);
                        }
                        ui.ctx().request_repaint();
                    }
                } else if response.clicked() {
                    hits = crate::brush::region(&self.editor, p);
                }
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
            let color = (self.tool != Tool::Erase).then_some(self.color);
            self.editor.stroke(hits, color, nearest_point);
            ui.ctx().request_repaint();
        }
        if let Some(i) = picked {
            self.color = i;
            self.tool = Tool::Draw;
        }
        self.last = pointer;
        if !ui.input(|i| i.pointer.primary_down()) {
            if self.editor.finish_stroke() {
                ui.ctx().request_repaint();
            }
            self.last = None;
        }
    }
}
