//! Reference photos remain in memory. Only decoded pixels reach the UI.
pub(super) mod trace;
pub(super) enum Action {
    Pick([u8; 3]),
    Trace,
}
use eframe::egui::*;
use image::ImageDecoder;
use std::{
    io::{self, Cursor, Read},
    path::PathBuf,
    sync::mpsc,
};
const MAX_BYTES: usize = 32 * 1024 * 1024;

fn validate_size(w: u32, h: u32) -> io::Result<()> {
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 40_000_000 || w.max(h) > 16384 {
        Err(io::Error::other(
            "Зображення завелике або пошкоджене. Максимум 40 Мп.",
        ))
    } else {
        Ok(())
    }
}
fn decode(bytes: &[u8]) -> io::Result<ColorImage> {
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::other("Максимальний розмір фото — 32 МБ"));
    }
    let bad = |_: image::ImageError| {
        io::Error::other("Не вдалося прочитати фото. Виберіть PNG, JPEG або WebP.")
    };
    let reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut decoder = reader.into_decoder().map_err(bad)?;
    let (w, h) = decoder.dimensions();
    validate_size(w, h)?;
    let orientation = decoder.orientation().map_err(bad)?;
    let mut im = image::DynamicImage::from_decoder(decoder).map_err(bad)?;
    im.apply_orientation(orientation);
    if w.max(h) > 2048 {
        im = im.thumbnail(2048, 2048);
    }
    let rgba = im.into_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        &rgba,
    ))
}
fn load(path: PathBuf) -> io::Result<ColorImage> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    decode(&bytes)
}
type Rgb = [u8; 3];
fn sample(image: &ColorImage, rect: Rect, p: Pos2) -> Option<Rgb> {
    if !rect.contains(p) || !rect.is_positive() {
        return None;
    }
    let uv = (p - rect.min) / rect.size();
    let x = (uv.x * image.width() as f32) as usize;
    let y = (uv.y * image.height() as f32) as usize;
    if x >= image.width() || y >= image.height() {
        return None;
    }
    let [r, g, b, a] = image
        .pixels()
        .get(y * image.width() + x)?
        .to_srgba_unmultiplied();
    (a > 0).then_some([r, g, b])
}
fn common(image: &ColorImage) -> Vec<Rgb> {
    use std::collections::BTreeMap;
    let mut bins = BTreeMap::<Rgb, (u32, [u32; 3])>::new();
    let stride = image.pixels().len().div_ceil(65536).max(1);
    for color in image.pixels().iter().step_by(stride) {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        if a < 128 {
            continue;
        }
        let rgb = [r, g, b];
        let (n, totals) = bins.entry(rgb.map(|v| v / 24)).or_default();
        *n += 1;
        for (sum, v) in totals.iter_mut().zip(rgb) {
            *sum += u32::from(v);
        }
    }
    let mut bins: Vec<_> = bins.into_values().collect();
    bins.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let mut result = Vec::<Rgb>::new();
    for (n, sums) in bins {
        let rgb = sums.map(|s| ((s + n / 2) / n) as u8);
        if result.iter().all(|c| {
            c.iter()
                .zip(rgb)
                .map(|(&a, b)| i32::from(a.abs_diff(b)).pow(2))
                .sum::<i32>()
                >= 32 * 32
        }) {
            result.push(rgb);
            if result.len() == 8 {
                break;
            }
        }
    }
    result
}
struct PhotoData {
    pixels: std::sync::Arc<ColorImage>,
    colors: Vec<Rgb>,
}
impl PhotoData {
    fn new(image: ColorImage) -> Self {
        let colors = common(&image);
        Self {
            pixels: std::sync::Arc::new(image),
            colors,
        }
    }
}
pub(super) struct Photo {
    data: Option<PhotoData>,
    picking: bool,
    pub open: bool,
    pending: Option<mpsc::Receiver<io::Result<PhotoData>>>,
    texture: Option<TextureHandle>,
    zoom: f32,
    opacity: f32,
    pos: Vec2,
    pinned: bool,
}
impl Default for Photo {
    fn default() -> Self {
        Self {
            open: false,
            data: None,
            picking: false,
            pending: None,
            texture: None,
            zoom: 1.,
            opacity: 1.,
            pos: Vec2::ZERO,
            pinned: false,
        }
    }
}
impl Photo {
    fn request(&mut self, ctx: &Context, file: PathBuf) {
        self.open = true;
        let (tx, rx) = mpsc::channel();
        let context = ctx.clone();
        let spawn = std::thread::Builder::new()
            .name("photo".into())
            .spawn(move || {
                let result = load(file).map(PhotoData::new);
                let _ = tx.send(result);
                context.request_repaint();
            });
        match spawn {
            Ok(_) => self.pending = Some(rx),
            Err(e) => super::files::error(e),
        }
    }
    pub(super) fn underlay(&self, painter: &Painter, area: Rect) {
        if self.pinned
            && let Some(texture) = &self.texture
        {
            painter.image(
                texture.id(),
                fitted(area, texture.resolution_vec2(), self.zoom, self.pos),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE.gamma_multiply(self.opacity),
            );
        }
    }
    fn reset(&mut self) {
        self.zoom = 1.;
        self.opacity = 1.;
        self.pos = Vec2::ZERO;
    }
    fn controls(&mut self, ui: &mut Ui, can_pick: bool, picked: &mut Option<Action>) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.pending.is_none(), Button::new("Вибрати фото…"))
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Фото", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
            {
                self.request(ui.ctx(), path);
            }
            if self.texture.is_some() {
                if ui.button("Вмістити").clicked() {
                    self.reset();
                }
                if ui.button("Прибрати").clicked() {
                    self.texture = None;
                    self.data = None;
                    self.picking = false;
                    self.pinned = false;
                }
            }
            if self.pending.is_some() {
                ui.spinner();
            }
        });
        ui.small("Перетягніть фото у вікно. Коліщатко змінює масштаб, миша пересуває фото.");
        if let Some(data) = &self.data {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(can_pick, |ui| ui.toggle_value(&mut self.picking, "Піпетка"));
                for &[r, g, b] in &data.colors {
                    let btn = Button::new("")
                        .fill(Color32::from_rgb(r, g, b))
                        .min_size(Vec2::splat(22.));
                    if ui
                        .add_enabled(can_pick, btn)
                        .on_hover_text(format!("#{r:02X}{g:02X}{b:02X}"))
                        .clicked()
                    {
                        *picked = Some(Action::Pick([r, g, b]));
                    }
                }
            });
            if self.picking {
                ui.small(
                    "Клацніть на фото, щоб взяти колір без урахування непрозорості підкладки.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.pinned, "Підкласти під схему");
                if ui
                    .add_enabled(can_pick, Button::new("Схема з фото…"))
                    .on_hover_text("Переглянути заповнення порожніх місць за фотографією")
                    .clicked()
                {
                    *picked = Some(Action::Trace);
                }
            });
            if self.pinned {
                ui.small("Перемістіть фото тут і закрийте вікно. Підкладка залишиться на полотні.");
            }
            ui.add(Slider::new(&mut self.opacity, 0.1..=1.).text("Непрозорість"));
        }
    }
    fn view(&mut self, ui: &mut Ui, can_pick: bool, picked: &mut Option<Action>) {
        let (response, painter) = ui.allocate_painter(
            ui.available_size().max(vec2(160., 100.)),
            Sense::click_and_drag(),
        );
        let area = response.rect;
        if let Some(t) = &self.texture {
            if response.dragged() {
                self.pos += response.drag_delta() / area.size();
            }
            if let Some(p) = response.hover_pos() {
                let scale = (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.005).exp())
                    .clamp(0.25, 12.);
                let anchor = (p - area.center()) / area.size();
                self.pos = anchor + (self.pos - anchor) * (scale / self.zoom);
                self.zoom = scale;
            }
            let sz = t.resolution_vec2();
            let bounds = fitted(area, sz, self.zoom, self.pos);
            painter.image(
                t.id(),
                bounds,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE.gamma_multiply(self.opacity),
            );
            if can_pick
                && self.picking
                && let Some(data) = &self.data
                && let Some(pos) = response.hover_pos()
                && let Some(rgb @ [r, g, b]) = sample(&data.pixels, bounds, pos)
            {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                painter.circle(
                    pos + vec2(18., -18.),
                    11.,
                    Color32::from_rgb(r, g, b),
                    Stroke::new(2., Color32::WHITE),
                );
                if response.clicked() {
                    *picked = Some(Action::Pick(rgb));
                }
            }
        } else {
            painter.rect_filled(area, 8., super::theme::PAPER);
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                "PNG   ·   JPEG   ·   WebP",
                FontId::proportional(15.),
                super::theme::MUTED,
            );
        }
    }
    pub(super) fn show(&mut self, ctx: &Context, can_pick: bool) -> Option<Action> {
        if self.pending.is_none()
            && let Some(file) = ctx.input(|i| i.raw.dropped_files.first().cloned())
        {
            self.request(ctx, file.path().to_owned());
        }
        if let Some(rx) = &self.pending {
            let ready = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(io::Error::other("Завантаження фото перервано")))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = ready {
                self.pending = None;
                match result {
                    Ok(data) => {
                        self.texture = Some(ctx.load_texture(
                            "reference",
                            std::sync::Arc::clone(&data.pixels),
                            TextureOptions::LINEAR,
                        ));
                        self.data = Some(data);
                        self.picking = false;
                        self.reset();
                        crate::diagnostics::record("Фото відкрито");
                    }
                    Err(e) => super::files::error(e),
                }
            }
        }
        if !self.open {
            return None;
        }
        let mut picked = None;
        let mut open = true;
        Window::new("Фото для змальовування")
            .default_size(vec2(366., 390.))
            .min_size(vec2(255., 200.))
            .open(&mut open)
            .show(ctx, |ui| {
                self.controls(ui, can_pick, &mut picked);
                self.view(ui, can_pick, &mut picked);
            });
        self.open = open;
        if picked.is_some() {
            self.picking = false;
            ctx.request_repaint();
        }
        picked
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoding_is_bounded_and_recognizes_data_without_filename()
    -> Result<(), Box<dyn std::error::Error>> {
        let pixels = decode(include_bytes!("../../assets/brand/biser-ok.png"))?;
        assert!(pixels.width() > 0 && pixels.width() <= 2048);
        assert!(decode(b"fake.jpg").is_err());
        assert!(decode(&[]).is_err());
        assert!(validate_size(25000, 25000).is_err());
        assert!(validate_size(0, 10).is_err());
        Ok(())
    }
}

fn fitted(area: Rect, image: Vec2, zoom: f32, offset: Vec2) -> Rect {
    let scale = (area.width() / image.x).min(area.height() / image.y) * zoom;
    Rect::from_center_size(area.center() + offset * area.size(), image * scale)
}
#[cfg(test)]
mod placement {
    use super::*;
    #[test]
    fn photo_tracks_canvas_scale_and_center() {
        let image = vec2(800., 400.);
        for scale in [1., 3.] {
            let area = Rect::from_center_size(pos2(120., 180.), vec2(200., 300.) * scale);
            let photo = fitted(area, image, 1.5, vec2(0.1, -0.2));
            assert_eq!(photo.size(), vec2(300., 150.) * scale);
            assert_eq!(photo.center(), area.center() + vec2(20., -60.) * scale);
        }
    }
}

#[cfg(test)]
mod sampling {
    use super::*;
    #[test]
    fn click_respects_offset_zoom_and_transparency() {
        let image = ColorImage::from_rgba_unmultiplied([2, 1], &[22, 44, 66, 255, 0, 0, 0, 0]);
        let r = Rect::from_min_size(pos2(-20., 30.), vec2(200., 100.));
        assert_eq!(sample(&image, r, pos2(79., 32.)), Some([22, 44, 66]));
        assert!(sample(&image, r, pos2(80., 40.)).is_none());
        assert!(sample(&image, r, pos2(-21., 30.)).is_none());
        assert!(sample(&image, r, pos2(180., 130.)).is_none());
    }
    #[test]
    fn common_swatches_ignore_transparency_and_remain_distinct() {
        let im = ColorImage::from_rgba_unmultiplied(
            [4, 1],
            &[
                100, 20, 30, 255, 100, 20, 30, 255, 0, 0, 0, 0, 0, 128, 255, 255,
            ],
        );
        assert_eq!(common(&im), [[100, 20, 30], [0, 128, 255]]);
    }
}
