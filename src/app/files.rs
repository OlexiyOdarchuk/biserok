use super::Studio;
use crate::pattern::Grid;
use crate::project::{self, Project, Sizing};
use eframe::egui::{Key, Modifiers, Ui, ViewportCommand};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use std::{
    fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

use super::recent::Recent;
type Mark = (u64, Sizing, bool);
#[derive(Default)]
pub(super) struct Files {
    pub(super) recent: Recent,
    pub(super) bookmarks: super::guide::bookmarks::Bookmarks,
    pub(super) print_open: bool,
    pub(super) print: crate::print::Options,
    pub(super) path: Option<PathBuf>,
    pub(super) draft: Option<PathBuf>,
    pub(super) lock: Option<fs::File>,
    pub(super) saved: Option<Mark>,
    pub(super) observed: Option<Mark>,
    pub(super) due: Option<Instant>,
}

pub(super) fn error(err: io::Error) {
    crate::diagnostics::error(err.kind());
    MessageDialog::new()
        .set_title("БісерОК • Помилка")
        .set_description(err.to_string())
        .show();
}
fn choose(ext: &str) -> Option<PathBuf> {
    let mut path = FileDialog::new()
        .add_filter(ext, &[ext])
        .set_file_name(format!("Схема.{ext}"))
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension(ext);
        if path.exists()
            && MessageDialog::new()
                .set_title("Замінити файл?")
                .set_description(path.display().to_string())
                .set_buttons(MessageButtons::YesNo)
                .show()
                != MessageDialogResult::Yes
        {
            return None;
        }
    }
    if !path.extension()?.eq_ignore_ascii_case(ext) {
        error(io::Error::other(format!(
            "Виберіть файл із розширенням .{ext}"
        )));
        return None;
    }
    Some(path)
}
impl Studio {
    fn mark(&self) -> Mark {
        (self.editor.revision, self.sizing, self.curved)
    }
    fn save_mark(&self) -> Option<Mark> {
        self.editor
            .saved_position()
            .map(|state| (state, self.sizing, self.curved))
    }
    pub(super) fn dirty(&self) -> bool {
        self.files.saved.is_none() || self.files.saved != self.save_mark()
    }
    pub(super) fn file_status(&self) -> String {
        self.files
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("Без назви"))
    }
    fn install(
        &mut self,
        (editor, sizing, curved): (crate::editor::Editor, Sizing, bool),
        path: Option<PathBuf>,
    ) {
        self.selection.cancel();
        self.construction = Default::default();
        self.tool = super::Tool::Draw;
        self.guide = Default::default();
        self.material_query.clear();
        self.highlight_color = false;
        self.tab = Default::default();
        self.report = None;
        self.editor = editor;
        self.figures.cancel();
        crate::diagnostics::record(if path.is_some() {
            "Відкрито проєкт"
        } else {
            "Відновлено чернетку"
        });
        self.files.print = Default::default();
        self.sizing = sizing;
        self.curved = curved;
        self.preview = None;
        self.last = None;
        self.fit();
        self.files.saved = path.as_ref().and_then(|_| self.save_mark());
        self.files.bookmarks.unbind();
        if let Some(file) = &path {
            match self.bytes() {
                Ok(bytes) => self.files.bookmarks.bind(file, &bytes),
                Err(e) => error(e),
            }
        }
        self.files.path = path;
        self.files.observed = Some(self.mark());
        self.files.due = None;
    }
    pub(super) fn recover(&mut self) -> io::Result<()> {
        let dirs = directories::ProjectDirs::from("", "BiserOK", "BiserOK")
            .ok_or_else(|| io::Error::other("Немає каталогу чернеток"))?;
        let folder = dirs.data_local_dir();
        fs::create_dir_all(folder)?;
        let lock = fs::File::create(folder.join("draft.lock"))?;
        lock.try_lock()
            .map_err(|_| io::Error::other("Чернетка зайнята. У цьому вікні зберігайте вручну."))?;
        self.files.lock = Some(lock);
        match super::guide::bookmarks::Bookmarks::open(folder.join("bookmarks.json")) {
            Ok(book) => self.files.bookmarks = book,
            Err(e) => error(io::Error::other(format!(
                "Не вдалося прочитати закладки. {e}"
            ))),
        }
        let recent = folder.join("recent.json");
        match Recent::load(recent.clone()) {
            Ok(list) => self.files.recent = list,
            Err(e) => {
                self.files.recent.file = Some(recent);
                error(io::Error::other(format!(
                    "Не вдалося відкрити список останніх схем. {e}"
                )));
            }
        }
        let path = folder.join("draft-v3.biser");
        if path.try_exists()? {
            let data = project::load(&path)?;
            if MessageDialog::new()
                .set_title("БісерОК")
                .set_description("Відновити незбережену схему? «Ні» видалить чернетку.")
                .set_buttons(MessageButtons::YesNo)
                .show()
                == MessageDialogResult::No
            {
                fs::remove_file(&path)?;
            } else {
                self.install(data, None);
            }
        }
        self.files.draft = Some(path);
        Ok(())
    }
    fn clear_draft(&mut self) {
        self.files.due = None;
        if let Some(path) = &self.files.draft
            && let Err(e) = fs::remove_file(path)
            && e.kind() != io::ErrorKind::NotFound
        {
            error(e);
        }
    }
    fn bytes(&self) -> io::Result<Vec<u8>> {
        Project::capture(&self.editor, &self.sizing, self.curved).encode()
    }
    fn checkpoint(&mut self) -> io::Result<()> {
        if !self.dirty() {
            self.clear_draft();
        } else if let Some(path) = &self.files.draft {
            project::write_atomic(path, &self.bytes()?)?;
        }
        Ok(())
    }
    fn is_draft(&self, path: &std::path::Path) -> bool {
        let Some(draft) = &self.files.draft else {
            return false;
        };
        let normalized = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
        normalized(path) == normalized(draft)
            || (path
                .file_name()
                .zip(draft.file_name())
                .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
                && path
                    .parent()
                    .zip(draft.parent())
                    .is_some_and(|(a, b)| normalized(a) == normalized(b)))
    }
    fn store(&mut self, path: PathBuf) -> io::Result<()> {
        if self.is_draft(&path) {
            return Err(io::Error::other("Виберіть інше ім’я файлу чернетки"));
        }
        self.editor.finish_stroke();
        let bytes = self.bytes()?;
        project::write_atomic(&path, &bytes)?;
        self.files.bookmarks.bind(&path, &bytes);
        self.remember(&path);
        self.files.path = Some(path);
        crate::diagnostics::record("Проєкт збережено");
        self.files.saved = self.save_mark();
        self.clear_draft();
        Ok(())
    }
    pub(super) fn save(&mut self, as_new: bool) -> bool {
        let path = if as_new {
            None
        } else {
            self.files.path.clone()
        };
        let Some(path) = path.or_else(|| choose("biser")) else {
            return false;
        };
        if let Err(e) = self.store(path) {
            error(e);
            return false;
        }
        true
    }
    pub(super) fn confirm_leave(&mut self) -> bool {
        if !self.dirty() {
            return true;
        }
        match MessageDialog::new()
            .set_title("БісерОК")
            .set_description("Зберегти зміни у схемі? «Ні» видалить незбережені зміни.")
            .set_buttons(MessageButtons::YesNoCancel)
            .show()
        {
            MessageDialogResult::Yes => self.save(false),
            MessageDialogResult::No => true,
            _ => false,
        }
    }
    pub(super) fn new_grid(&mut self, preset: Option<Grid>) {
        if self.confirm_leave() {
            self.clear_draft();
            if let Some(grid) = preset {
                self.editor.draft = grid;
                self.curved = false;
                self.sizing = Sizing::default();
            }
            self.guide = Default::default();
            self.material_query.clear();
            self.highlight_color = false;
            self.editor.create();
            self.fit();
            self.tab = Default::default();
            self.report = None;
            self.color = 0;
            self.figures.cancel();
            self.last = None;
            crate::diagnostics::record("Нова сітка");
            self.construction = Default::default();
            self.selection.cancel();
            self.tool = super::Tool::Draw;
            self.preview = None;
            self.files.print = Default::default();
            self.files.path = None;
            self.files.bookmarks.unbind();
            self.files.saved = None;
        }
    }
    fn remember(&mut self, path: &std::path::Path) {
        if let Err(e) = self.files.recent.remember(path.to_owned()) {
            error(io::Error::other(format!(
                "Не вдалося оновити список останніх схем. {e}"
            )));
        }
    }
    fn open_file(&mut self) {
        if let Some(path) = FileDialog::new()
            .add_filter("Схема", &["biser"])
            .pick_file()
        {
            self.open_path(path);
        }
    }
    pub(super) fn open_path(&mut self, path: PathBuf) {
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("biser"))
            || self.is_draft(&path)
        {
            error(io::Error::other("Виберіть файл проєкту .biser"));
            return;
        }
        if !self.confirm_leave() {
            return;
        }
        match project::load(&path) {
            Ok(data) => {
                self.clear_draft();
                self.remember(&path);
                self.install(data, Some(path));
            }
            Err(e) => error(e),
        }
    }
    fn print_dialog(&mut self, ui: &Ui) {
        use eframe::egui::{DragValue, Modal, TextEdit};

        let settings = &mut self.files.print;
        let modal = Modal::new(eframe::egui::Id::unique("print-options")).show(ui.ctx(), |ui| {
            ui.set_width(355.);
            ui.heading("Друк на A4");
            ui.label("Схема та легенда кольорів на кожному аркуші");
            ui.add(
                TextEdit::singleline(&mut settings.title)
                    .hint_text("Назва схеми")
                    .char_limit(26),
            );
            ui.add(
                TextEdit::singleline(&mut settings.author)
                    .hint_text("Автор або майстерня")
                    .char_limit(38),
            );
            ui.checkbox(&mut settings.cover, "Обкладинка з оглядом усієї схеми");
            ui.checkbox(
                &mut settings.rulers,
                "Нумерація рядів і сітка 5 × 5 для прямокутних схем",
            );
            ui.checkbox(&mut settings.rows, "Додати запис кольорів по рядах");
            if settings.rows {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut settings.order.reverse, false, "Зліва");
                    ui.selectable_value(&mut settings.order.reverse, true, "Справа");
                    ui.checkbox(&mut settings.order.alternate, "Чергувати");
                });
            }
            ui.horizontal(|ui| {
                ui.label("Грамів на 1000 бісерин");
                ui.add(
                    DragValue::new(&mut settings.grams_per_thousand)
                        .speed(0.1)
                        .range(0.0..=1000.),
                );
            });
            ui.small("0 — без ваги. Для всіх кольорів діє одна мірка.");
            ui.separator();
            ui.horizontal(|ui| {
                let export = ui.button("Зберегти PDF…").clicked();
                if ui.button("Скасувати").clicked() {
                    ui.close();
                }
                export
            })
            .inner
        });
        if modal.inner {
            self.files.print_open = false;
            self.pdf();
        } else if modal.should_close() {
            self.files.print_open = false;
        }
    }
    fn pdf(&self) {
        if let Some(path) = choose("pdf")
            && let Err(e) = crate::print::render(&self.editor, &self.files.print)
                .and_then(|b| project::write_atomic(&path, &b))
        {
            error(e);
        }
    }
    pub(super) fn file_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Файл", |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            self.status.menu(ui);
            ui.menu_button("Нова схема", |ui| {
                for (label, grid) in [
                    ("Силянка · 5 ярусів", Grid::uniform(9, 5, 4)),
                    ("Гердан · 48 × 18", Grid::Loom(48, 18)),
                    ("Вільне полотно · 48 × 32", Grid::Free(48, 32)),
                ] {
                    if ui.button(label).clicked() {
                        ui.close();
                        self.new_grid(Some(grid));
                    }
                }
            });
            if ui
                .add_enabled(
                    !self.guide.active && !self.editor.previewing(),
                    eframe::egui::Button::new("Мої мотиви…"),
                )
                .clicked()
            {
                ui.close();
                self.open_library();
            }
            if ui.button("Фото для змальовування…").clicked() {
                ui.close();
                self.photo.open = true;
            }
            ui.checkbox(&mut self.rulers, "Нумерація та сітка    F3");
            if ui.button("Довідка та клавіші    F1").clicked() {
                ui.close();
                self.help_open = true;
            }
            if ui.button("Журнал подій…").clicked() {
                ui.close();
                self.log_open = true;
            }
            ui.separator();
            if ui.button("Відкрити…    Ctrl+O").clicked() {
                ui.close();
                self.open_file();
            }
            if !self.files.recent.paths.is_empty() {
                ui.menu_button("Останні схеми", |ui| {
                    let mut chosen = None;
                    for path in &self.files.recent.paths {
                        if ui
                            .button(path.file_name().unwrap_or_default().to_string_lossy())
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            chosen = Some(path.clone());
                        }
                    }
                    ui.separator();
                    if ui.button("Очистити список").clicked() {
                        ui.close();
                        if let Err(e) = self.files.recent.clear() {
                            error(e);
                        }
                    }
                    if let Some(path) = chosen {
                        ui.close();
                        self.open_path(path);
                    }
                });
            }
            if ui.button("Зберегти    Ctrl+S").clicked() {
                ui.close();
                self.save(false);
            }
            if ui.button("Зберегти як…    Ctrl+Shift+S").clicked() {
                ui.close();
                self.save(true);
            }
            ui.separator();
            if ui.button("Експорт у PNG…").clicked() {
                ui.close();
                if let Some(path) = choose("png")
                    && let Err(e) = crate::png::render(&self.editor, self.curved)
                        .and_then(|b| project::write_atomic(&path, &b))
                {
                    error(e);
                }
            }
            if ui.button("Експорт у PDF…    Ctrl+P").clicked() {
                ui.close();
                self.files.print.order = self.guide.order;
                self.files.print_open = true;
            }
        })
        .response
        .on_hover_text("Збереження й друк стосуються чинної схеми без попереднього перегляду");
    }
    pub(super) fn file_events(&mut self, ui: &Ui) {
        let printing = self.files.print_open;
        if printing {
            self.print_dialog(ui);
        }
        let key = |m, k| {
            !printing
                && self.library.is_none()
                && !self.help_open
                && self.trace.is_none()
                && self.palette_edit.is_none()
                && ui.input_mut(|i| i.consume_key(m, k))
        };
        if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save(true);
        } else if key(Modifiers::COMMAND, Key::S) {
            self.save(false);
        } else if key(Modifiers::COMMAND, Key::O) {
            self.open_file();
        } else if key(Modifiers::COMMAND, Key::P) {
            self.files.print.order = self.guide.order;
            self.files.print_open = true;
            ui.ctx().request_repaint();
        }
        if ui.input(|i| i.viewport().close_requested()) {
            if !self.confirm_leave() {
                ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            } else {
                self.clear_draft();
            }
            return;
        }
        if self.files.draft.is_none() {
            return;
        }
        let now = Instant::now();
        if self.files.observed != Some(self.mark()) {
            self.files.observed = Some(self.mark());
            self.files.due = Some(now + Duration::from_millis(600));
        }
        if let Some(due) = self.files.due {
            if now >= due {
                self.files.due = None;
                if let Err(e) = self.checkpoint() {
                    error(e);
                }
            } else {
                ui.ctx().request_repaint_after(due - now);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn print_hotkey_inherits_guide_order_without_changing_document() {
        use eframe::egui::*;
        let mut app = Studio::new();
        let ctx = Context::default();
        crate::app::theme::setup(&ctx);
        app.start_guide();
        app.guide.order.alternate = true;
        app.guide.order.reverse = true;
        let events = [true, false].map(|pressed| Event::Key {
            key: Key::P,
            physical_key: Some(Key::P),
            pressed,
            repeat: false,
            modifiers: Modifiers::CTRL | Modifiers::COMMAND,
        });
        crate::app::tests::frame(&ctx, &mut app, events.into(), vec![]);
        assert!(
            app.files.print_open
                && app.files.print.order.alternate
                && app.files.print.order.reverse
        );
        assert!(!app.dirty());
    }
    #[test]
    fn returning_to_saved_state_removes_the_draft_but_a_branch_is_dirty() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let mut s = Studio::new();
        let draft = folder.path().join("draft-v3.biser");
        s.files.draft = Some(draft.clone());
        s.editor.accept();
        s.store(folder.path().join("saved.biser"))?;
        s.editor.clear_colors();
        s.checkpoint()?;
        assert!(draft.exists());
        s.undo();
        assert!(!s.dirty());
        s.checkpoint()?;
        assert!(!draft.exists());
        s.undo();
        assert!(s.dirty());
        s.redo();
        assert!(!s.dirty());
        s.undo();
        s.editor.set_swatch(
            3,
            crate::palette::Swatch {
                rgb: [1, 2, 3],
                code: "A".into(),
            },
        );
        assert!(s.dirty());
        Ok(())
    }
    #[test]
    fn saving_during_a_stroke_separates_later_edits() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let mut s = Studio::new();
        s.editor.stroke([(0, 3)], Some(10), None);
        assert!(s.dirty());
        s.store(folder.path().join("a.biser"))?;
        assert!(!s.dirty());
        s.editor.stroke([(0, 3)], Some(11), None);
        s.editor.finish_stroke();
        s.undo();
        assert_eq!(s.editor.colors().get(&(0, 3)), Some(&10));
        assert!(!s.dirty());
        Ok(())
    }
    #[test]
    fn unsaved_marker_is_separate_from_filename() {
        let mut app = Studio::new();
        assert!(!app.dirty());
        app.editor.accept();
        assert!(app.dirty());
        assert_eq!(app.file_status(), "Без назви");
    }
    #[test]
    fn recovery_tracks_edits_and_never_overwrites_original() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("original.biser");
        let draft = dir.path().join("draft-v3.biser");
        let mut app = Studio::new();
        app.files.draft = Some(draft.clone());
        app.store(path.clone())?;
        let before = app.editor.colors().len();
        app.editor.accept();
        assert!(app.dirty());
        app.checkpoint()?;
        assert_eq!(project::load(&path)?.0.colors().len(), before);
        let mut other = Studio::new();
        other.files.print.author = "Попередній автор".into();
        other.files.print.title = "Стара схема".into();
        other.install(project::load(&draft)?, None);
        assert!(other.dirty());
        assert!(other.files.print.title.is_empty() && other.files.print.author.is_empty());
        assert_eq!(app.editor.colors(), other.editor.colors());
        assert!(app.store(dir.path().join("DRAFT-V3.biser")).is_err());
        app.store(path)?;
        assert!(!app.dirty() && !draft.exists());
        app.curved = true;
        app.checkpoint()?;
        assert!(draft.exists());
        app.curved = false;
        app.checkpoint()?;
        assert!(!draft.exists());
        Ok(())
    }
}
