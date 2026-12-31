//! Desktop view and input routing. Editing commands live in editor.
mod canvas;
mod construction;
mod figures;
mod files;
mod fringe;
mod guide;
mod inspect;
mod materials;
mod palette;
mod photo;
mod recent;
mod release;
mod selection;
mod shortcuts;
mod sizing;
mod theme;
mod toolbar;
use crate::editor::Editor;
use crate::project::Sizing;
use eframe::egui::*;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use release::Event as UpdateEvent;
use release::ReleaseState;
pub(crate) use release::UpdateWorker;
pub(crate) type Restart = std::sync::Arc<std::sync::atomic::AtomicBool>;

use theme::PAPER;
pub(crate) use theme::setup;

#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Line,
    Fill,
    Draw,
    Erase,
    Pick,
    Pan,
    Select,
    Strand,
}

pub(crate) struct Studio {
    editor: Editor,
    guide: guide::Guide,
    files: files::Files,
    logo: Option<TextureHandle>,
    photo: photo::Photo,
    trace: Option<photo::trace::Trace>,
    palette_edit: Option<palette::Draft>,
    log_open: bool,
    help_open: bool,
    status: ReleaseState,
    restart: Restart,
    sizing: Sizing,
    preview: Option<crate::editor::resize::Preview>,
    construction: construction::History,
    strand_count: u16,
    fringe: fringe::Settings,
    trim: bool,
    library: Option<selection::library::Library>,
    selection: selection::Selection,
    tool: Tool,
    color: usize,
    curved: bool,
    zoom: f32,
    pan: Vec2,
    panels: bool,
    symbols: bool,
    rulers: bool,
    tab: inspect::Tab,
    report: Option<inspect::Report>,
    reserve: u8,
    show_unused: bool,
    material_query: String,
    highlight_color: bool,
    copied_until: Option<f64>,
    last: Option<Pos2>,
    figures: figures::Figures,
}
impl Studio {
    fn new() -> Self {
        Self {
            editor: Editor::demo(),
            guide: Default::default(),
            files: files::Files {
                saved: Some((0, Sizing::default(), false)),
                ..Default::default()
            },
            logo: None,
            palette_edit: None,
            photo: Default::default(),
            trace: None,
            log_open: false,
            help_open: false,
            status: ReleaseState::new(None),
            restart: Default::default(),
            sizing: Sizing::default(),
            preview: None,
            construction: Default::default(),
            strand_count: 3,
            fringe: Default::default(),
            trim: false,
            library: None,
            selection: Default::default(),
            tool: Tool::Draw,
            color: 0,
            zoom: 1.,
            curved: false,
            pan: Vec2::ZERO,
            panels: true,
            symbols: false,
            rulers: false,
            tab: Default::default(),
            report: None,
            reserve: 0,
            show_unused: false,
            material_query: String::new(),
            highlight_color: false,
            copied_until: None,
            last: None,
            figures: Default::default(),
        }
    }

    pub(crate) fn with_window(
        logo: TextureHandle,
        worker: Option<UpdateWorker>,
        restart: Restart,
    ) -> Self {
        let mut studio = Self {
            logo: Some(logo),
            status: ReleaseState::new(worker),
            restart,
            ..Self::new()
        };
        if let Err(e) = studio.recover() {
            files::error(e);
        }
        studio
    }
    fn show(&mut self, ui: &mut Ui) {
        let dropped = ui.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if self.library.is_none()
            && !self.help_open
            && self.trace.is_none()
            && self.palette_edit.is_none()
            && !self.files.print_open
            && let Some(file) = dropped.first()
        {
            let path = file.path().to_owned();
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("biser"))
            {
                self.open_path(path);
            } else {
                self.photo.request(ui.ctx(), path);
            }
        }
        let was_blocked = self.library.is_some() || self.help_open || self.trace.is_some();
        if self.library.is_none() && self.trace.is_none() {
            self.help(ui.ctx());
        }
        self.trace_dialog(ui.ctx());
        let blocked = was_blocked || self.help_open;
        self.color_dialog(ui.ctx());
        self.update_banner(ui);
        let can_pick = !self.editor.previewing()
            && self.palette_edit.is_none()
            && !self.guide.active
            && !self.files.print_open
            && !blocked;
        if self.trace.is_none()
            && let Some(action) = self.photo.show(ui.ctx(), can_pick)
        {
            match action {
                photo::Action::Pick(rgb) => self.sample_color(rgb),
                photo::Action::Trace => self.preview_photo(ui.ctx()),
            }
        }
        if self.log_open {
            Window::new("Журнал подій")
                .open(&mut self.log_open)
                .default_width(490.)
                .show(ui.ctx(), |ui| {
                    let text = crate::diagnostics::text();
                    ui.horizontal(|ui| {
                        if ui.button("Копіювати журнал").clicked() {
                            ui.ctx().copy_text(text.clone());
                        }
                        if ui.button("Очистити").clicked()
                            && let Err(e) = crate::diagnostics::clear()
                        {
                            files::error(e);
                        }
                    });
                    ui.small(
                        "Останні 200 подій на цьому пристрої. Автоматичного надсилання немає.",
                    );
                    ScrollArea::vertical()
                        .max_height(320.)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.add(
                                TextEdit::multiline(&mut text.as_str())
                                    .font(TextStyle::Monospace)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });
        }
        if !blocked
            && !self.guide.active
            && !self.files.print_open
            && self.palette_edit.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F6))
        {
            self.start_guide();
        }
        if self.guide.active {
            self.read_rows(ui);
            self.file_events(ui);
            return;
        }
        if self.selection.revision != self.editor.revision
            || self.editor.previewing()
            || self.tool != Tool::Select
        {
            self.selection.cancel();
            self.selection.revision = self.editor.revision;
        }
        if !blocked
            && !ui.ctx().egui_wants_keyboard_input()
            && !self.files.print_open
            && self.palette_edit.is_none()
        {
            self.shortcuts(ui);
            if self.tab != inspect::Tab::Links {
                self.selection_keys(ui);
            }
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
                self.figures.cancel();
                if self.tab == inspect::Tab::Links {
                    self.tab = Default::default();
                }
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
                self.redo();
            } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.undo();
            }
        }
        self.panels(ui);
        if self.report.as_ref().is_some_and(|r| {
            r.revision != self.editor.revision
                || (self.tab != inspect::Tab::Links && r.route.is_none())
        }) {
            self.report = None;
        }
        if self.tool != Tool::Line
            || self.editor.previewing()
            || self.selection.revision != self.editor.revision
        {
            self.figures.cancel();
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(PAPER))
            .show(ui, |ui| {
                if self.editor.previewing() {
                    self.editor.dismiss();
                } else if self.tab == inspect::Tab::Links {
                    self.editor.dismiss();
                    ui.small(
                        if self.active_route().is_some_and(|r| r.current().is_some()) {
                            "Плетіння · Пробіл — наступна бісерина · Backspace — попередня"
                        } else if self.active_route().is_some() {
                            "Маршрут · клацайте бісерини по черзі · Ctrl+Z скасовує перехід"
                        } else {
                            "Огляд зв’язків · виберіть дві бісерини · Esc повертає до схеми"
                        },
                    );
                } else if self.tool == Tool::Line {
                    self.editor.dismiss();
                    self.figures.bar(ui, &self.editor);
                } else if self.tool == Tool::Fill {
                    self.editor.dismiss();
                    ui.small(
                        if matches!(self.editor.grid(), crate::pattern::Grid::Tiers(..)) {
                            "Заливка за кольором уздовж ромбів, перемичок і низок"
                        } else {
                            "Клацніть ділянку для заливки · сусідні клітинки одного кольору"
                        },
                    );
                } else if self.tool == Tool::Strand {
                    self.editor.dismiss();
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Вниз");
                        ui.add(DragValue::new(&mut self.strand_count).range(1..=100));
                        ui.label("шт.");
                        ui.toggle_value(&mut self.trim, "Зняти одну");
                        self.fringe_menu(ui);
                        ui.small("Клацніть нижню бісерину силянки");
                    });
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
        self.library_dialog(ui.ctx());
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
    use crate::{completion, pattern::Grid};
    #[derive(Debug)]
    pub(super) struct File(pub(super) std::path::PathBuf);
    impl DroppedFile for File {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    pub(super) fn click(ctx: &Context, s: &mut Studio, label: &str) -> Result<(), String> {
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
    pub(super) fn frame(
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
    #[test]
    fn compact_window_shows_all_drawing_toggles_and_preserves_filename() {
        let ctx = Context::default();
        setup(&ctx);
        let mut s = Studio::new();
        let name = "Довга назва силянки на п’ять ярусів.biser";
        s.files.path = Some(name.into());
        s.editor.accept();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 460.))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| s.show(ui));
        out.textures_delta.clear();
        for label in ["Дзеркало", "Літери", "Підказки"] {
            assert!(out.shapes.iter().any(|shape|matches!(&shape.shape, Shape::Text(t) if t.galley.text()==label && shape.clip_rect.contains_rect(Rect::from_min_size(t.pos,t.galley.size())))),"{label}");
        }
        assert_eq!(s.file_status(), name);
    }
    #[test]
    fn project_drop_opens_once_and_respects_modal_dialogs() -> std::io::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("Схема.BISER");
        let ctx = Context::default();
        setup(&ctx);
        let mut s = Studio::new();
        let mut e = Editor::demo();
        e.draft = Grid::Free(14, 15);
        e.create();
        std::fs::write(
            &path,
            crate::project::Project::capture(&e, &s.sizing, false).encode()?,
        )?;
        let drop_file = |s: &mut Studio| {
            frame(
                &ctx,
                s,
                vec![],
                vec![std::sync::Arc::new(File(path.clone()))],
            );
        };
        s.files.print_open = true;
        frame(
            &ctx,
            &mut s,
            vec![],
            vec![std::sync::Arc::new(File(
                "assets/brand/biser-ok.png".into(),
            ))],
        );
        assert!(!s.photo.open && s.files.recent.paths.is_empty());
        s.files.print_open = false;
        drop_file(&mut s);
        assert!(s.editor.grid() == &Grid::Free(14, 15));
        assert!(!s.photo.open && !s.dirty());
        assert_eq!(s.files.recent.paths, vec![path]);
        Ok(())
    }
    #[test]
    fn changing_a_diamond_and_adding_a_tier_undo_before_ink() {
        let mut s = Studio::new();
        s.editor.accept();
        let original = s.editor.colors().clone();
        let initial = s.editor.draft.clone();
        let first = Grid::uniform(9, 4, 3);
        s.change_construction(first.clone(), false);
        s.change_construction(Grid::uniform(9, 5, 3), true);
        s.undo();
        assert!(s.editor.draft == first && !s.curved);
        s.undo();
        assert!(s.editor.draft == initial);
        assert_eq!(s.editor.colors(), &original);
        s.redo();
        assert!(s.editor.draft == first);
    }
    #[test]
    fn painting_after_undo_discards_the_construction_redo() {
        let mut s = Studio::new();
        let initial = s.editor.draft.clone();
        s.change_construction(Grid::uniform(9, 5, 3), false);
        s.undo();
        s.editor.accept();
        assert!(s.editor.revision > 0);
        s.redo();
        assert!(s.editor.draft == initial);
    }
    #[test]
    fn right_click_opens_color_editor_and_escape_dismisses_it() -> Result<(), &'static str> {
        let mut studio = Studio::new();
        let ctx = Context::default();
        theme::setup(&ctx);
        let frame = |studio: &mut Studio, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1140., 720.))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| studio.show(ui));
            out.textures_delta.clear();
            out
        };
        let out = frame(&mut studio, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Circle(c) if c.fill == COLORS[3] && c.center.y > 650. => Some(c.center),
                _ => None,
            })
            .ok_or("quick palette")?;
        for pressed in [true, false] {
            frame(
                &mut studio,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert!(studio.palette_edit.is_some());
        for _ in 0..3 {
            frame(&mut studio, vec![]);
        }
        assert!(studio.palette_edit.is_some());
        frame(
            &mut studio,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(studio.palette_edit.is_none());
        Ok(())
    }
    #[test]
    fn apply_and_cancel_remain_visible_with_twelve_tiers() {
        let mut s = Studio::new();
        s.editor.draft = Grid::uniform(9, 12, 4);
        let ctx = Context::default();
        theme::setup(&ctx);
        for _ in 0..2 {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 500.))),
                    ..Default::default()
                },
                |ui| s.show(ui),
            );
            out.textures_delta.clear();
        }
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 500.))),
                ..Default::default()
            },
            |ui| s.show(ui),
        );
        out.textures_delta.clear();
        for title in ["Додати до малюнка", "Повернутися до малюнка"]
        {
            assert!(out.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text()==title && s.clip_rect.contains(t.pos) && t.pos.y<415.)), "{title}");
        }
    }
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
