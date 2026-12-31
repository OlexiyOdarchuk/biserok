//! Propose colors for empty bead positions without modifying the drawing.
use super::Photo;
use crate::{editor::Editor, motif::Fragment};
use eframe::egui::*;

use crate::app::Studio;
use crate::layout::Layout;

fn distance([r, g, b]: [u8; 3], [x, y, z]: [u8; 3]) -> i32 {
    let mean = (i32::from(r) + i32::from(x)) / 2;
    let square = |a: u8, b: u8| i32::from(a.abs_diff(b)).pow(2);
    (512 + mean) * square(r, x) + 1024 * square(g, y) + (767 - mean) * square(b, z)
}

impl Photo {
    fn propose(&self, editor: &Editor, curved: bool) -> Option<Fragment> {
        let data = self.data.as_ref()?;
        if editor.previewing() {
            return None;
        }
        let layout = Layout::drawing(editor.grid(), curved, editor.points());
        let (w, h) = layout.size();
        let area = Rect::from_min_size(pos2(-0.5, -0.5), vec2(w + 1., h + 1.));
        let image = &data.pixels;
        let bounds = super::fitted(
            area,
            vec2(image.width() as f32, image.height() as f32),
            self.zoom,
            self.pos,
        );
        let mut insert = std::collections::BTreeMap::new();
        for &point in editor.points() {
            if editor.colors().contains_key(&point) {
                continue;
            }
            let (x, y) = layout.place(point);
            let Some(rgb) = super::sample(image, bounds, pos2(x, y)) else {
                continue;
            };
            if let Some((i, _)) = editor
                .palette()
                .0
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| distance(rgb, s.rgb))
            {
                insert.insert(point, i);
            }
        }
        Some(Fragment {
            remove: Default::default(),
            insert,
        })
    }
}

pub(in crate::app) struct Trace {
    edit: Fragment,
    texture: TextureHandle,
}

impl Studio {
    pub(in crate::app) fn preview_photo(&mut self, ctx: &Context) {
        if let Some(edit) = self.photo.propose(&self.editor, self.curved) {
            let pixels = crate::png::raster(&self.editor, self.curved, Some(&edit), 960.);
            let size = [pixels.width() as usize, pixels.height() as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, pixels.as_raw());
            let texture = ctx.load_texture("photo-proposal", image, TextureOptions::LINEAR);
            self.trace = Some(Trace { edit, texture });
            ctx.request_repaint();
        }
    }
    pub(in crate::app) fn trace_dialog(&mut self, ctx: &Context) {
        let Some(trace) = &self.trace else { return };
        let n = trace.edit.insert.len();
        let modal=Modal::new(Id::unique("photo-proposal")).show(ctx,|ui|{
            let size=vec2(540.,(ctx.content_rect().height()-200.).clamp(150.,380.));
            ui.set_width(size.x);
            ui.heading("Схема з фотографії");
            let (area,_)=ui.allocate_exact_size(size,Sense::hover());
            ui.painter().rect_filled(area,6.,crate::app::theme::PAPER);
            let bounds=super::fitted(area,trace.texture.resolution_vec2(),1.,Vec2::ZERO);
            ui.painter().image(trace.texture.id(),bounds,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);
            if n==0{
                ui.label("Під фото немає вільних місць. Змініть масштаб чи положення фото або створіть порожню схему.");
            }else{
                ui.label(format!("Нових бісерин · {n}. Кольори взято з палітри схеми."));
                ui.small("Уже зафарбовані місця не зміняться. Ctrl+Z скасує заповнення.");
            }
            ui.horizontal(|ui|{
                let apply=ui.add_enabled(n>0,Button::new("Заповнити схему")).clicked();
                if ui.button("Повернутися до фото").clicked(){ui.close();}
                apply
            }).inner
        });
        if modal.inner {
            if self.editor.apply_fragment(&trace.edit) {
                self.photo.open = false;
                self.photo.pinned = false;
                self.choose_tool(crate::app::Tool::Draw);
                crate::diagnostics::record("Схему заповнено за фото");
            }
            self.trace = None;
        } else if modal.should_close() {
            self.trace = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::super::PhotoData;
    use super::*;
    use crate::pattern::Grid as Pattern;
    #[test]
    fn image_preview_respects_alpha_existing_ink_and_single_undo() -> Result<(), &'static str> {
        let mut editor = Editor::demo();
        editor.draft = Pattern::Free(4, 1);
        editor.create();
        editor.stroke([(1, 0)], Some(3), None);
        editor.finish_stroke();
        let original = editor.colors().clone();
        let photo = Photo {
            data: Some(PhotoData::new(ColorImage::from_rgba_unmultiplied(
                [4, 1],
                &[
                    150, 52, 81, 255, 0, 0, 0, 255, 255, 255, 255, 0, 221, 64, 53, 255,
                ],
            ))),
            ..Default::default()
        };
        let proposal = photo.propose(&editor, false).ok_or("expected a preview")?;
        assert_eq!(&original, editor.colors());
        assert_eq!(proposal.insert.len(), 2);
        assert_eq!(proposal.insert.get(&(0, 0)), Some(&0));
        assert_eq!(proposal.insert.get(&(3, 0)), Some(&1));
        assert!(editor.apply_fragment(&proposal));
        assert_eq!(editor.colors().len(), 3);
        editor.undo();
        assert_eq!(&original, editor.colors());
        Ok(())
    }
    #[test]
    fn panning_toward_right_limits_fill_to_covered_beads() {
        let mut editor = Editor::demo();
        editor.draft = Pattern::Free(2, 1);
        editor.create();
        let photo = Photo {
            pos: vec2(0.5, 0.),
            data: Some(PhotoData::new(ColorImage::filled([2, 1], Color32::WHITE))),
            ..Default::default()
        };
        let proposal = photo.propose(&editor, false);
        assert_eq!(
            proposal.map(|p| p.insert),
            Some(std::collections::BTreeMap::from([((1, 0), 7)]))
        );
    }
}

#[cfg(test)]
mod workflow {
    use super::*;
    use crate::pattern::Grid as Pattern;
    #[derive(Debug)]
    struct File(std::path::PathBuf);
    impl DroppedFile for File {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    fn frame(
        ctx: &Context,
        s: &mut Studio,
        events: Vec<Event>,
        dropped_files: Vec<DroppedFileHandle>,
    ) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1050., 680.))),
            events,
            dropped_files,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| s.show(ui));
        out.textures_delta.clear();
        out
    }
    fn click(ctx: &Context, s: &mut Studio, label: &str) -> Result<(), String> {
        let mut pos = None;
        for _ in 0..5 {
            let out = frame(ctx, s, vec![], vec![]);
            pos = out.shapes.iter().find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.),
                _ => None,
            });
        }
        let pos = pos.ok_or_else(|| format!("missing button {label}"))?;
        for pressed in [true, false] {
            frame(
                ctx,
                s,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    },
                ],
                vec![],
            );
        }
        Ok(())
    }
    #[test]
    fn drop_preview_commit_and_undo() -> Result<(), Box<dyn std::error::Error>> {
        let ctx = Context::default();
        crate::app::theme::setup(&ctx);
        let mut s = Studio::new();
        s.editor.draft = Pattern::Free(40, 40);
        s.editor.create();
        let start = s.editor.revision;
        let file = std::fs::canonicalize("assets/brand/biser-ok.png")?;
        frame(&ctx, &mut s, vec![], vec![std::sync::Arc::new(File(file))]);
        for _ in 0..200 {
            frame(&ctx, &mut s, vec![], vec![]);
            if s.photo.data.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(s.photo.open && s.photo.data.is_some());
        click(&ctx, &mut s, "Схема з фото…")?;
        assert!(s.trace.is_some());
        assert_eq!(s.editor.revision, start);
        click(&ctx, &mut s, "Заповнити схему")?;
        assert!(s.trace.is_none() && !s.editor.colors().is_empty());
        s.undo();
        assert!(s.editor.colors().is_empty());
        Ok(())
    }
}
