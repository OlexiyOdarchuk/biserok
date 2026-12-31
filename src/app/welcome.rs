//! One release only. Decode frames on demand, without retaining the entire clip.
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use image::{AnimationDecoder, codecs::webp::WebPDecoder};
use std::{
    io::{self, Cursor},
    path::Path,
    time::{Duration, Instant},
};

fn claim(folder: &Path, version: &str) -> io::Result<bool> {
    if version != "0.2.0" {
        return Ok(false);
    }
    match std::fs::File::create_new(folder.join("welcome-0.2.0.seen")) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}
fn decoder() -> image::ImageResult<WebPDecoder<Cursor<&'static [u8]>>> {
    WebPDecoder::new(Cursor::new(
        include_bytes!("../../assets/welcome.webp").as_slice(),
    ))
}
pub(super) struct Welcome {
    frames: image::Frames<'static>,
    texture: Option<TextureHandle>,
    next: Instant,
}
impl Welcome {
    pub(super) fn start() -> Option<Self> {
        let folder = crate::diagnostics::folder()?;
        if !claim(&folder, env!("CARGO_PKG_VERSION")).ok()? {
            return None;
        }
        Some(Self {
            frames: decoder().ok()?.into_frames(),
            texture: None,
            next: Instant::now(),
        })
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let now = Instant::now();
        if now >= self.next {
            let Some(Ok(f)) = self.frames.next() else {
                return false;
            };
            let (n, d) = f.delay().numer_denom_ms();
            self.next = now + Duration::from_millis(u64::from((n / d.max(1)).clamp(10, 200)));
            let b = f.buffer();
            let pixels =
                ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], b);
            if let Some(t) = &mut self.texture {
                t.set(pixels, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "welcome",
                    pixels,
                    TextureOptions::LINEAR,
                ));
            }
        }
        ui.ctx()
            .request_repaint_after(self.next.saturating_duration_since(Instant::now()));
        let mut skip = ui.input(|i| i.key_pressed(egui::Key::Escape));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(255, 244, 236)))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &self.texture {
                        let scale = (ui.available_width() / 960.)
                            .min((ui.available_height() - 60.) / 540.)
                            .clamp(0.1, 1.);
                        ui.add_space(((ui.available_height() - 540. * scale - 46.) / 2.).max(0.));
                        ui.image((texture.id(), texture.resolution_vec2() * scale));
                    }
                    skip |= ui.button("Пропустити").clicked();
                });
            });
        !skip
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn show_once_only_in_020() -> std::io::Result<()> {
        let d = tempfile::tempdir()?;
        assert!(!claim(d.path(), "0.1.1")?);
        assert!(!claim(d.path(), "0.2.1")?);
        assert!(claim(d.path(), "0.2.0")?);
        assert!(!claim(d.path(), "0.2.0")?);
        assert!(!claim(d.path(), "0.2.1")?);
        Ok(())
    }
    #[test]
    fn approved_clip_decodes() -> image::ImageResult<()> {
        let mut frames = decoder()?.into_frames();
        let first = frames.next().transpose()?;
        assert_eq!(first.map(|f| f.buffer().dimensions()), Some((960, 540)));
        assert!(frames.next().transpose()?.is_some());
        Ok(())
    }
}
