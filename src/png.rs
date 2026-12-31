//! Transparent rendering of the active drawing without guides or reference photos.
use crate::{editor::Editor, layout::Layout, pattern::Grid};
use image::{ImageEncoder, Rgba, RgbaImage};
use std::io;

pub fn raster(
    editor: &Editor,
    curved: bool,
    preview: Option<&crate::motif::Fragment>,
    limit: f32,
) -> RgbaImage {
    let layout = Layout::drawing(editor.grid(), curved, editor.points());
    let (w, h) = layout.size();
    let step = 24_f32.min(limit / (1. + w.max(h)));
    let mut image = RgbaImage::new(
        ((w + 1.) * step).ceil() as u32,
        ((h + 1.) * step).ceil() as u32,
    );
    let radius = step * 0.39;
    for &point in editor.points() {
        let color = editor
            .colors()
            .get(&point)
            .or_else(|| preview?.insert.get(&point))
            .and_then(|&i| editor.palette().0.get(i));
        if color.is_none() && matches!(editor.grid(), Grid::Free(..)) {
            continue;
        }
        let [r, g, b] = color.map_or([255; 3], |s| s.rgb);
        let (x, y) = layout.place(point);
        let (cx, cy) = ((x + 0.5) * step, (y + 0.5) * step);
        for py in (cy - radius - 1.) as u32..=(cy + radius + 1.) as u32 {
            for px in (cx - radius - 1.) as u32..=(cx + radius + 1.) as u32 {
                let d = radius - (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy);
                if d > -0.5
                    && let Some(pixel) = image.get_pixel_mut_checked(px, py)
                {
                    let alpha = ((d + 0.5).min(1.) * 255.) as u8;
                    *pixel = if d < 0.8 && radius > 1.5 {
                        Rgba([135, 125, 128, alpha])
                    } else {
                        Rgba([r, g, b, alpha])
                    };
                }
            }
        }
    }
    image
}
pub fn render(editor: &Editor, curved: bool) -> io::Result<Vec<u8>> {
    let image = raster(editor, curved, None, 4096.);
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(io::Error::other)?;
    Ok(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn free_background_and_custom_rgb() -> Result<(), Box<dyn std::error::Error>> {
        let mut e = Editor::demo();
        e.draft = Grid::Free(2, 1);
        e.create();
        e.set_swatch(
            0,
            crate::palette::Swatch {
                rgb: [7, 39, 246],
                code: String::new(),
            },
        );
        e.stroke([(0, 0)], Some(0), None);
        let image = image::load_from_memory(&render(&e, false)?)?.into_rgba8();
        assert_eq!(image.dimensions(), (48, 24));
        assert_eq!(
            image.get_pixel_checked(12, 12).map(|p| p.0),
            Some([7, 39, 246, 255])
        );
        assert_eq!(image.get_pixel_checked(36, 12).map(|p| p.0), Some([0; 4]));
        Ok(())
    }
}
