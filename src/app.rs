//! Desktop view and input routing. Editing commands live in editor.
mod canvas;
mod construction;
mod files;
mod recent;
mod release;
mod selection;
mod sizing;
mod theme;
mod toolbar;
use crate::project::Sizing;
use crate::{
    editor::Editor,
    pattern::{Grid, Point},
};
use eframe::egui::*;
use release::ReleaseState;
pub(crate) use release::UpdateWorker;
use std::collections::BTreeSet;
use theme::PAPER;
pub(crate) use theme::setup;

#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Draw,
    Erase,
    Pick,
    Pan,
    Select,
}

pub(crate) struct Studio {
    editor: Editor,
    files: files::Files,
    logo: Option<TextureHandle>,
    status: ReleaseState,
    sizing: Sizing,
    preview: Option<(Grid, BTreeSet<Point>)>,
    selection: selection::Selection,
    tool: Tool,
    color: usize,
    curved: bool,
    zoom: f32,
    pan: Vec2,
    panels: bool,
    materials: bool,
    last: Option<Pos2>,
}
impl Studio {
    fn new() -> Self {
        Self {
            editor: Editor::demo(),
            files: files::Files {
                saved: Some((0, Sizing::default(), false)),
                ..Default::default()
            },
            logo: None,
            status: ReleaseState::Manual,
            sizing: Sizing::default(),
            preview: None,
            selection: Default::default(),
            tool: Tool::Draw,
            color: 0,
            zoom: 1.,
            curved: false,
            pan: Vec2::ZERO,
            panels: true,
            materials: false,
            last: None,
        }
    }

    pub(crate) fn with_window(logo: TextureHandle, worker: Option<UpdateWorker>) -> Self {
        let mut studio = Self {
            logo: Some(logo),
            status: worker.map_or(ReleaseState::Manual, ReleaseState::Checking),
            ..Self::new()
        };
        if let Err(e) = studio.recover() {
            files::error(e);
        }
        studio
    }
    fn show(&mut self, ui: &mut Ui) {
        self.status.poll();
        if self.selection.revision != self.editor.revision
            || self.editor.previewing()
            || self.tool != Tool::Select
        {
            self.selection.cancel();
            self.selection.revision = self.editor.revision;
        }
        if !ui.ctx().egui_wants_keyboard_input() && !self.files.print_open {
            self.selection_keys(ui);
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
                if self.editor.hints().is_empty() {
                    self.panels = !self.panels;
                } else {
                    self.editor.accept();
                }
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.editor.dismiss();
                self.selection.cancel();
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Space)) {
                self.editor.assist = true;
                self.editor.refresh();
            }
            if ui.input_mut(|i| {
                i.consume_key(Modifiers::COMMAND, Key::Y)
                    || i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            }) {
                self.editor.redo();
            } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.editor.undo();
            }
        }
        self.panels(ui);
        CentralPanel::default()
            .frame(Frame::NONE.fill(PAPER))
            .show(ui, |ui| {
                if self.editor.previewing() {
                    self.editor.dismiss();
                } else if self.tool == Tool::Select {
                    if self.selection.revision != self.editor.revision {
                        self.selection.cancel();
                        self.selection.revision = self.editor.revision;
                    }
                    Frame::NONE
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| self.selection_bar(ui));
                } else if self.editor.assist {
                    Frame::NONE
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| self.hint_bar(ui));
                }
                self.canvas(ui);
            });
        self.file_events(ui);
    }
}
impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::theme::COLORS;
    use super::*;
    use crate::completion;
    #[test]
    fn laptop_layout_renders_beads_and_accepts_a_click() {
        let mut studio = Studio::new();
        let ctx = Context::default();
        theme::setup(&ctx);
        let mut frame = |events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 576.))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| studio.show(ui));
            out.textures_delta.clear();
            out
        };
        let output = frame(vec![]);
        let centers: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Circle(c) if c.radius > 2. && c.fill == COLORS[6] => Some(c.center),
                _ => None,
            })
            .filter(|p| p.y < 500.)
            .collect();
        assert!(centers.len() > 10);
        let pos = centers[0];
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        let edited = studio.editor.colors().clone();
        studio.editor.undo();
        assert_ne!(&edited, studio.editor.colors());
        assert_eq!(studio.editor.colors(), Studio::new().editor.colors());
    }

    #[test]
    fn demo_accept_dismiss_and_undo_with_keyboard() {
        let ctx = Context::default();
        theme::setup(&ctx);
        let mut studio = Studio::new();
        let original = studio.editor.colors().clone();
        assert!(original.len() < studio.editor.points().len());
        let key = |studio: &mut Studio, key: Key, modifiers: Modifiers| {
            let events = [true, false].map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            let mut out = ctx.run_ui(
                RawInput {
                    events: std::iter::once(Event::ModifiersChanged(modifiers))
                        .chain(events)
                        .collect(),
                    ..Default::default()
                },
                |ui| studio.show(ui),
            );
            out.textures_delta.clear();
        };
        key(&mut studio, Key::Escape, Modifiers::NONE);
        assert!(studio.editor.hints().is_empty());
        assert_eq!(studio.editor.colors(), &original);
        key(&mut studio, Key::Space, Modifiers::COMMAND);
        assert_eq!(
            studio.editor.hints().first().map(|h| h.kind),
            Some(completion::Kind::Right)
        );
        key(&mut studio, Key::Tab, Modifiers::NONE);
        assert!(studio.panels);
        assert!(studio.editor.colors().len() > original.len());
        key(&mut studio, Key::Z, Modifiers::COMMAND);
        assert_eq!(studio.editor.colors(), &original);
        key(&mut studio, Key::Y, Modifiers::COMMAND);
        assert!(studio.editor.colors().len() > original.len());
        key(&mut studio, Key::Z, Modifiers::COMMAND);
        key(&mut studio, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(studio.editor.colors().len() > original.len());
        key(&mut studio, Key::Z, Modifiers::COMMAND);
        assert_eq!(studio.editor.colors(), &original);
        assert!(studio.editor.hints().is_empty());
    }
}
