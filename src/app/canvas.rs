use super::Studio;
use super::{
    Tool,
    theme::{COLORS, WINE},
};
use crate::layout::Layout;
use crate::pattern::Grid;
use crate::pattern::Point;
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};
pub(super) struct Preview {
    grid: Grid,
    points: BTreeSet<Point>,
    colors: BTreeMap<Point, usize>,
    revision: u64,
}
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
        if preview
            && self
                .preview
                .as_ref()
                .is_none_or(|p| &p.grid != grid || p.revision != self.editor.revision)
        {
            let (points, colors) = self
                .editor
                .extension_preview()
                .unwrap_or_else(|| (grid.points(), BTreeMap::new()));
            self.preview = Some(Preview {
                grid: grid.clone(),
                points,
                colors,
                revision: self.editor.revision,
            });
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
        }
        let (points, colors) = match &self.preview {
            Some(p) if preview => (&p.points, &p.colors),
            _ => (self.editor.points(), self.editor.colors()),
        };
        let layout = Layout::drawing(grid, self.curved, points);
        let (w, h) = layout.size();
        let size = vec2(w, h);
        let extension = self.editor.can_extend();
        if preview {
            painter.text(
                rect.left_top() + vec2(10., 6.),
                Align2::LEFT_TOP,
                if extension {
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
        let mirrored =
            self.editor.mirror && !preview && matches!(self.tool, Tool::Draw | Tool::Erase);
        let axis = rect.center().x + self.pan.x;
        if mirrored {
            painter.vline(
                axis,
                rect.y_range(),
                Stroke::new(1., WINE.gamma_multiply(0.6)),
            );
        }
        let mut strand = None;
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
                        Tool::Pan | Tool::Strand | Tool::Select => {}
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
                colors.get(&point).and_then(|&i| COLORS.get(i)).copied()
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
