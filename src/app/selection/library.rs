use super::{Editor, Grid, Motif, Studio, Tool};
use crate::project::{self, Project};
use eframe::egui::*;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const PREFIX: &str = "Мотив — ";

fn title(path: &Path) -> Option<&str> {
    path.file_stem()?.to_str()?.strip_prefix(PREFIX)
}

fn entries(dir: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file()
            && path.extension().is_some_and(|s| s == "biser")
            && title(&path).is_some()
        {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn save(dir: &Path, name: &str, e: &Editor, m: &Motif) -> io::Result<PathBuf> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 60
        || name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return Err(io::Error::other(
            "Введіть назву до 60 символів без службових знаків",
        ));
    }
    let path = dir.join(format!("{PREFIX}{name}.biser"));
    let bytes = Project::selection(e, m)?.encode()?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&path).map_err(|err| {
        if err.error.kind() == io::ErrorKind::AlreadyExists {
            io::Error::other("Такий мотив уже є. Виберіть іншу назву")
        } else {
            err.error
        }
    })?;
    Ok(path)
}

fn prepare(saved: &Editor, target: &Editor, match_rgb: bool) -> Option<Motif> {
    if target.previewing()
        || matches!(saved.grid(), Grid::Tiers(..)) != matches!(target.grid(), Grid::Tiers(..))
    {
        return None;
    }
    let mut motif = Motif::capture(saved, saved.colors().keys().copied())?;
    if match_rgb {
        motif.adapt_palette(saved.palette(), target.palette());
    }
    Some(motif)
}

pub(in crate::app) struct Library {
    dir: PathBuf,
    paths: Vec<PathBuf>,
    current: Option<PathBuf>,
    saved: Option<Editor>,
    prepared: Option<(bool, u64, Motif)>,
    name: String,
    filter: String,
    match_rgb: bool,
    deleting: bool,
    error: String,
}

impl Library {
    fn open(dir: PathBuf) -> io::Result<Self> {
        let paths = entries(&dir)?;
        let mut lib = Self {
            dir,
            paths,
            current: None,
            saved: None,
            prepared: None,
            name: String::new(),
            filter: String::new(),
            match_rgb: true,
            deleting: false,
            error: String::new(),
        };
        lib.select(lib.paths.first().cloned());
        Ok(lib)
    }
    fn select(&mut self, path: Option<PathBuf>) {
        self.error.clear();
        self.deleting = false;
        self.current = path;
        self.saved = None;
        self.prepared = None;
        if let Some(path) = &self.current {
            match project::load(path) {
                Ok((editor, _, _)) => self.saved = Some(editor),
                Err(err) => self.error = format!("Не вдалося відкрити мотив. {err}"),
            }
        }
    }
    fn store(&mut self, e: &Editor, m: &Motif) -> io::Result<()> {
        let path = save(&self.dir, &self.name, e, m)?;
        self.paths.push(path.clone());
        self.paths.sort();
        self.name.clear();
        self.filter.clear();
        self.select(Some(path));
        Ok(())
    }
    fn list(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("Пошук за назвою")
                .desired_width(195.),
        );
        let query = self.filter.trim().to_lowercase();
        if !self
            .current
            .as_deref()
            .and_then(title)
            .is_some_and(|label| label.to_lowercase().contains(&query))
        {
            let found = self
                .paths
                .iter()
                .find(|path| title(path).is_some_and(|label| label.to_lowercase().contains(&query)))
                .cloned();
            if found != self.current {
                self.select(found);
            }
        }
        if self.current.is_none() {
            ui.small("Збігів немає");
        }
        let mut pick = None;
        ScrollArea::vertical()
            .id_salt("motifs")
            .max_height(183.)
            .show(ui, |ui| {
                for path in &self.paths {
                    if let Some(label) = title(path)
                        && label.to_lowercase().contains(&query)
                        && ui
                            .selectable_label(self.current.as_ref() == Some(path), label)
                            .clicked()
                    {
                        pick = Some(path.clone());
                    }
                }
            });
        if pick.is_some() {
            self.select(pick);
        }
    }
    fn panel(&mut self, ui: &mut Ui, editor: &Editor, selection: Option<&Motif>) -> Option<Motif> {
        ui.set_width(512.);
        ui.horizontal(|ui| {
            ui.heading("Мої мотиви");
            ui.with_layout(eframe::egui::Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Закрити").clicked() {
                    ui.close();
                }
            });
        });
        if let Some(m) = selection {
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.name)
                        .char_limit(60)
                        .desired_width(228.)
                        .hint_text("Назва нового мотиву"),
                );
                if ui
                    .add_enabled(
                        !self.name.trim().is_empty(),
                        Button::new(format!("Зберегти виділене · {}", m.source().len())),
                    )
                    .clicked()
                    && let Err(err) = self.store(editor, m)
                {
                    self.error = err.to_string();
                }
            });
        } else {
            ui.small("Щоб додати мотив, обведіть його інструментом «Виділити».");
        }
        ui.separator();
        let mut insert = None;
        if self.paths.is_empty() {
            ui.label("Бібліотека поки порожня.");
        } else {
            ui.columns(2, |cols| {
                let [left, right] = cols else {
                    return;
                };
                self.list(left);
                if let Some(saved) = &self.saved {
                    let mesh = matches!(saved.grid(), Grid::Tiers(..));
                    right.strong(format!(
                        "{} · {} шт.",
                        if mesh {
                            "Силянка"
                        } else {
                            "Гердан / вільна сітка"
                        },
                        saved.colors().len()
                    ));
                    if self.prepared.as_ref().is_none_or(|(rgb, rev, _)| {
                        *rgb != self.match_rgb || *rev != editor.revision
                    }) {
                        self.prepared = prepare(saved, editor, self.match_rgb)
                            .map(|m| (self.match_rgb, editor.revision, m));
                    }
                    let prepared = self.prepared.as_ref().map(|(_, _, m)| m);
                    thumbnail(right, saved, editor, prepared);
                    if let Some(m) = prepared {
                        right.horizontal(|ui| {
                            ui.selectable_value(&mut self.match_rgb, true, "Близькі кольори");
                            ui.selectable_value(&mut self.match_rgb, false, "За літерами");
                        });
                        if right.button("Вставити мотив").clicked() {
                            insert = Some(m.clone());
                        }
                    } else {
                        right.label(if mesh {
                            "Відкрийте силянку для вставлення."
                        } else {
                            "Відкрийте гердан або вільну сітку."
                        });
                    }
                }
            });
            ui.separator();
            if let Some(path) = self.current.clone() {
                ui.horizontal_wrapped(|ui| {
                    if self.deleting {
                        ui.label("Видалити з бібліотеки?");
                        if ui.button("Так, видалити").clicked() {
                            match fs::remove_file(&path) {
                                Ok(()) => {
                                    self.paths.retain(|p| p != &path);
                                    self.select(self.paths.first().cloned());
                                }
                                Err(e) => self.error = e.to_string(),
                            }
                        }
                        if ui.button("Залишити").clicked() {
                            self.deleting = false;
                        }
                    } else if ui.button("Видалити…").clicked() {
                        self.deleting = true;
                    }
                    ui.label(title(&path).unwrap_or_default());
                });
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(crate::app::theme::WINE, &self.error);
        }
        insert
    }
}

fn thumbnail(ui: &mut Ui, saved: &Editor, target: &Editor, prepared: Option<&Motif>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 115.), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6., crate::app::theme::PAPER);
    let layout = crate::layout::Layout::drawing(saved.grid(), false, saved.points());
    let (points, palette) = match prepared {
        Some(m) => (m.source(), crate::app::theme::swatches(target)),
        None => (saved.colors(), crate::app::theme::swatches(saved)),
    };
    if points.is_empty() {
        return;
    }
    let mut bounds = Rect::NOTHING;
    for &p in points.keys() {
        let (x, y) = layout.place(p);
        bounds.extend_with(pos2(x, y));
    }
    let scale = ((rect.width() - 10.) / (bounds.width() + 1.))
        .min((rect.height() - 10.) / (bounds.height() + 1.))
        .clamp(0.01, 23.);
    for (&p, &index) in points {
        if let Some(&c) = palette.get(index) {
            let (x, y) = layout.place(p);
            let center = rect.center() + (pos2(x, y) - bounds.center()) * scale;
            painter.circle(
                center,
                (scale * 0.4).max(0.6),
                c,
                Stroke::new(0.6, Color32::from_black_alpha(55)),
            );
        }
    }
}

impl Studio {
    pub(in crate::app) fn open_library(&mut self) {
        let result = directories::ProjectDirs::from("", "BiserOK", "BiserOK")
            .ok_or_else(|| io::Error::other("Недоступна тека мотивів"))
            .and_then(|dirs| Library::open(dirs.data_local_dir().join("motifs")));
        match result {
            Ok(lib) => self.library = Some(lib),
            Err(err) => crate::app::files::error(err),
        }
    }
    pub(in crate::app) fn library_dialog(&mut self, ctx: &Context) {
        let Some(lib) = &mut self.library else {
            return;
        };
        let selection = self.selection.selected.as_ref().filter(|_| {
            self.selection.revision == self.editor.revision && self.selection.placement.is_none()
        });
        let modal = Modal::new(Id::unique("library"))
            .show(ctx, |ui| lib.panel(ui, &self.editor, selection));
        if modal.should_close() {
            self.library = None;
        } else if let Some(m) = modal.inner {
            self.choose_tool(Tool::Select);
            self.selection.cancel();
            self.selection.revision = self.editor.revision;
            self.selection.stage(m, false);
            self.library = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_saves_and_reopens_for_staged_insertion() -> Result<(), Box<dyn std::error::Error>> {
        use crate::app::tests::click;
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        crate::app::theme::setup(&ctx);
        let mut s = Studio::new();
        s.editor.draft = Grid::Free(5, 2);
        s.editor.create();
        s.editor.stroke([(1, 0), (1, 1)], Some(0), None);
        s.editor.finish_stroke();
        s.tool = Tool::Select;
        s.selection.revision = s.editor.revision;
        s.selection.selected = Motif::capture(&s.editor, [(1, 0), (1, 1)]);
        let mut lib = Library::open(dir.path().to_owned())?;
        lib.name = "Квіти".into();
        s.library = Some(lib);
        click(&ctx, &mut s, "Зберегти виділене · 2")?;
        assert_eq!(entries(dir.path())?.len(), 1);
        click(&ctx, &mut s, "Закрити")?;
        assert!(s.library.is_none());
        s.editor.draft = Grid::Loom(4, 3);
        s.editor.create();
        s.library = Some(Library::open(dir.path().to_owned())?);
        if let Some(lib) = &mut s.library {
            lib.filter = "інший".into();
        }
        crate::app::tests::frame(&ctx, &mut s, vec![], vec![]);
        assert!(
            s.library
                .as_ref()
                .is_some_and(|lib| lib.current.is_none() && lib.saved.is_none())
        );
        if let Some(lib) = &mut s.library {
            lib.filter = "КВІТ".into();
        }
        click(&ctx, &mut s, "Вставити мотив")?;
        assert!(s.library.is_none() && s.selection.placement.is_some());
        assert!(s.editor.colors().is_empty());
        s.library = Some(Library::open(dir.path().to_owned())?);
        click(&ctx, &mut s, "Видалити…")?;
        click(&ctx, &mut s, "Залишити")?;
        assert_eq!(entries(dir.path())?.len(), 1);
        click(&ctx, &mut s, "Видалити…")?;
        click(&ctx, &mut s, "Так, видалити")?;
        assert!(entries(dir.path())?.is_empty());
        Ok(())
    }
    #[test]
    fn library_round_trip_only_selected_beads_preserves_palette_and_refuses_overwrite()
    -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut e = Editor::demo();
        e.draft = Grid::Loom(5, 2);
        e.create();
        e.stroke([(0, 0), (1, 0), (4, 1)], Some(3), None);
        e.finish_stroke();
        let mut swatch = e
            .palette()
            .0
            .get(7)
            .cloned()
            .ok_or_else(|| io::Error::other("missing swatch"))?;
        swatch.code = "test".into();
        e.set_swatch(3, swatch);
        let m =
            Motif::capture(&e, [(0, 0), (1, 0)]).ok_or_else(|| io::Error::other("selection"))?;
        let path = save(dir.path(), "Рута", &e, &m)?;
        assert!(save(dir.path(), "Рута", &e, &m).is_err());
        for invalid in [" ", "../abc", "a\\b", "a:b", "x?", "a\nб"] {
            assert!(save(dir.path(), invalid, &e, &m).is_err());
        }
        assert_eq!(entries(dir.path())?, vec![path.clone()]);
        let (saved, _, _) = project::load(&path)?;
        assert_eq!(saved.colors(), m.source());
        assert_eq!(
            saved.palette().0.get(3).map(|s| s.code.as_str()),
            Some("test")
        );
        let mut target = Editor::demo();
        assert!(prepare(&saved, &target, true).is_none());
        target.draft = Grid::Free(4, 2);
        target.create();
        for (match_rgb, expected) in [(true, 7), (false, 3)] {
            let motif =
                prepare(&saved, &target, match_rgb).ok_or_else(|| io::Error::other("motif"))?;
            let edit = motif
                .place(&target, (1, 1), false, 1)
                .map_err(|_| io::Error::other("placement"))?;
            assert_eq!(edit.insert, [((1, 1), expected), ((2, 1), expected)].into());
            assert!(target.apply_fragment(&edit));
            target.undo();
            assert!(target.colors().is_empty());
        }
        Ok(())
    }
}
