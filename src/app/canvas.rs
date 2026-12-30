use super::Studio;
use super::{
    Tool,
    theme::{COLORS, WINE},
};
use crate::pattern::{Grid, HALF};
use eframe::egui::*;
impl Studio {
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
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        let moving = self.tool == Tool::Pan || ui.input(|i| i.key_down(Key::Space));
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
        let grid = &self.editor.draft;
        if preview && self.preview.as_ref().is_none_or(|(g, _)| g != grid) {
            self.preview = Some((grid.clone(), grid.points()));
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
        }
        let points = if preview {
            self.preview
                .as_ref()
                .map_or(self.editor.points(), |(_, p)| p)
        } else {
            self.editor.points()
        };
        let (width, height) = grid.bounds();
        let (sx, ratio) = match grid {
            Grid::Tiers(..) => (3. / HALF as f32, 1.),
            Grid::Loom(..) => (1., 0.82),
        };
        let size = vec2(width as f32 * sx, height as f32 * ratio);
        if preview {
            painter.text(
                rect.left_top() + vec2(10., 6.),
                Align2::LEFT_TOP,
                "Перегляд · Створіть сітку для малювання",
                FontId::proportional(13.),
                WINE,
            );
        }
        let step = ((rect.width() - 32.) / (size.x + 1.5))
            .min((rect.height() - 32.) / (size.y + 1.5))
            .min(40.)
            * self.zoom;
        let origin = rect.center() + self.pan - size * step / 2.;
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
        let mut hits = Vec::new();
        let mut nearest_point = None;
        let mut picked = None;
        let mut nearest = f32::INFINITY;
        for &point @ (x, y) in points {
            let pos = origin + vec2(x as f32 * sx, y as f32 * ratio) * step;
            if !rect.expand(radius).contains(pos) {
                continue;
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
                        Tool::Pan => {}
                    }
                }
            }
            let ghost = self
                .editor
                .hints()
                .first()
                .and_then(|h| h.colors.get(&point))
                .and_then(|&i| COLORS.get(i));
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
            let color = if preview {
                Some(Color32::from_rgb(211, 170, 167))
            } else {
                self.editor
                    .colors()
                    .get(&point)
                    .and_then(|&i| COLORS.get(i))
                    .copied()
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
        if !hits.is_empty() {
            let color = (self.tool == Tool::Draw).then_some(self.color);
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
