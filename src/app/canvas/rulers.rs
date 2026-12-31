//! Screen-space guides. Keep labels pinned to the viewport while panning.
use crate::{app::theme, layout::Layout, pattern::Grid};
use eframe::egui::*;

fn interval(pitch: f32, min: f32) -> i32 {
    [1, 5, 10, 25, 50, 100, 200, 500]
        .into_iter()
        .find(|&n| n as f32 * pitch >= min)
        .unwrap_or(1000)
}

pub(super) fn draw(painter: &Painter, grid: &Grid, layout: &Layout, origin: Pos2, step: f32) {
    let Layout::Flat { sx, sy, .. } = layout else {
        return;
    };
    let mesh = matches!(grid, Grid::Tiers(..));
    let (width, height) = layout.size();
    let last_row = (height / sy).round() as i32;
    let cell = vec2(if mesh { 1. } else { *sx }, *sy) * step;
    let bounds = Rect::from_min_max(
        origin - cell / 2.,
        origin + vec2(width, height) * step + cell / 2.,
    );
    let clip = painter.clip_rect();
    let label = |pos: Pos2, align: Align2, n: i32| {
        painter.text(
            pos,
            align,
            n.to_string(),
            FontId::monospace(10.),
            theme::DARK,
        );
    };
    let stroke = Stroke::new(1., theme::WINE.gamma_multiply(0.28));
    if matches!(grid, Grid::Free(..)) && step >= 10. {
        let faint = Stroke::new(0.7, theme::WINE.gamma_multiply(0.12));
        for row in 0..=last_row + 1 {
            painter.hline(bounds.x_range(), bounds.top() + cell.y * row as f32, faint);
        }
        for col in 0..=grid.bounds().0 + 1 {
            painter.vline(bounds.left() + cell.x * col as f32, bounds.y_range(), faint);
        }
    }
    let stride = interval(cell.y, 14.);
    for row in 0..=last_row {
        let y = origin.y + row as f32 * cell.y;
        if !clip.y_range().contains(y) {
            continue;
        }
        if (row + 1) % stride == 0 || row == 0 {
            label(
                pos2((bounds.left() - 3.).max(clip.left() + 20.), y),
                Align2::RIGHT_CENTER,
                row + 1,
            );
        }
        if !mesh && row < last_row && (row + 1) % 5 == 0 && cell.y >= 2. {
            painter.hline(bounds.x_range(), y + cell.y / 2., stroke);
        }
    }
    if mesh {
        return;
    }
    let stride = interval(cell.x, 25.);
    let last = grid.bounds().0;
    for col in 0..=last {
        let x = origin.x + col as f32 * cell.x;
        if !clip.x_range().contains(x) {
            continue;
        }
        if (col + 1) % stride == 0 || col == 0 {
            label(
                pos2(x, (bounds.top() - 2.).max(clip.top() + 12.)),
                Align2::CENTER_BOTTOM,
                col + 1,
            );
        }
        if col < last && (col + 1) % 5 == 0 && cell.x >= 2. {
            painter.vline(x + cell.x / 2., bounds.y_range(), stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loom_numbers_include_shorter_last_row() {
        let mut s = crate::app::Studio::new();
        s.editor.draft = Grid::Loom(4, 13);
        s.editor.create();
        s.panels = false;
        s.rulers = true;
        let ctx = Context::default();
        theme::setup(&ctx);
        let out = crate::app::tests::frame(&ctx, &mut s, vec![], vec![]);
        for row in 1..=13 {
            assert!(out.shapes.iter().any(|shape|matches!(&shape.shape,Shape::Text(t) if t.galley.text()==row.to_string())),"missing row {row}");
        }
    }
}
