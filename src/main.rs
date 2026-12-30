#![warn(clippy::unwrap_used, clippy::expect_used, clippy::clone_on_ref_ptr)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod completion;
mod pattern;
mod theme;
use theme::*;
#[cfg(any(test, all(windows, target_arch = "x86_64")))]
mod update;
use eframe::egui::{self, *};
use pattern::{Grid, HALF, Ink, Point, Tier};
use std::collections::BTreeSet;

const COLORS: [Color32; 8] = [
    WINE,
    Color32::from_rgb(222, 63, 53),
    Color32::from_rgb(233, 168, 59),
    Color32::from_rgb(40, 115, 92),
    Color32::from_rgb(54, 100, 164),
    Color32::from_rgb(117, 78, 137),
    Color32::from_rgb(42, 37, 42),
    Color32::WHITE,
];

fn main() -> eframe::Result {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if update::windows::launch_cached() {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/brand/biser-ok.png"))
        .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
    let logo =
        ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([1140., 720.])
            .with_min_inner_size([760., 460.]),
        ..Default::default()
    };
    eframe::run_native(
        "Бісер ОК · Прототип",
        options,
        Box::new(|cc| {
            theme::setup(&cc.egui_ctx);
            #[cfg(all(windows, target_arch = "x86_64"))]
            let worker = Some(update::windows::start(cc.egui_ctx.clone()));
            #[cfg(not(all(windows, target_arch = "x86_64")))]
            let worker = None;
            let studio = Studio {
                logo: Some(
                    cc.egui_ctx
                        .load_texture("biser-ok", logo, TextureOptions::LINEAR),
                ),
                status: worker.map_or(ReleaseState::Manual, ReleaseState::Checking),
                ..Studio::new()
            };
            Ok(Box::new(studio))
        }),
    )
}

#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Draw,
    Erase,
    Pick,
    Pan,
}

struct Sample {
    x: i32,
    y: i32,
}
struct Sizing {
    mesh: Sample,
    loom: Sample,
    target: i32,
    clasp: i32,
}

impl Sizing {
    fn show(&mut self, ui: &mut Ui, grid: &mut Grid) {
        let mesh = matches!(grid, Grid::Tiers(..));
        let sample = if mesh { &mut self.mesh } else { &mut self.loom };
        ui.small("Введіть мірки свого зразка. Початкові значення наведені для прикладу.");
        egui::Grid::new("sample").num_columns(2).show(ui, |ui| {
            let mut field = |label: &str, value: &mut i32, min, factor: f64| {
                ui.label(label);
                ui.add(
                    DragValue::new(value)
                        .range(min..=100_000)
                        .custom_formatter(move |v, _| {
                            format!("{:.2}", v / factor).replace('.', ",")
                        })
                        .custom_parser(move |s| {
                            s.replace(',', ".")
                                .parse::<f64>()
                                .ok()
                                .filter(|v| v.is_finite())
                                .map(|v| (v * factor).round())
                        }),
                );
                ui.end_row();
            };
            field(
                if mesh {
                    "Крок ромба, мм"
                } else {
                    "Крок стовпця, мм"
                },
                &mut sample.x,
                1,
                10.,
            );
            field(
                if mesh {
                    "Висота ярусу, мм"
                } else {
                    "Крок ряду, мм"
                },
                &mut sample.y,
                1,
                10.,
            );
            field("Застібка, см", &mut self.clasp, 0, 100.);
            field("Уся довжина, см", &mut self.target, 1, 100.);
        });
        let (count, pitch, limit, unit) = match grid {
            Grid::Tiers(w, _) => (w, sample.x, 60, "ромбів"),
            Grid::Loom(_, h) => (h, sample.y, 300, "рядів"),
        };
        let Some((a, b)) = pattern::fit(self.target, self.clasp, pitch) else {
            ui.colored_label(WINE, "Застібка має бути коротшою за виріб.");
            return;
        };
        for n in a..=b {
            let length = f64::from(n * pitch + self.clasp) / 100.;
            if ui
                .add_enabled(
                    n <= limit,
                    Button::new(format!("{n} {unit} · {length:.2} см").replace('.', ","))
                        .selected(n == *count),
                )
                .clicked()
            {
                *count = n;
            }
        }
        if b > limit {
            ui.small(format!("Межа прототипу — {limit} {unit}."));
        }
        let (x, y) = grid.dimensions(sample.x, sample.y, self.clasp);
        let (length, width) = if mesh { (x, y) } else { (y, x) };
        ui.strong(format!("Довжина ≈ {:.2} см", length as f64 / 100.).replace('.', ","));
        if matches!(grid, Grid::Tiers(_,rows) if rows.iter().any(|r|r.bridge>0 || Some(r.size)!=rows.first().map(|t|t.size)))
        {
            ui.small("Для різних ярусів ширину потрібно виміряти окремо.");
        } else {
            ui.label(format!("Ширина ≈ {:.2} см", width as f64 / 100.).replace('.', ","));
        }
    }
}

type UpdateWorker = std::sync::mpsc::Receiver<Result<Option<String>, String>>;
enum ReleaseState {
    Manual,
    Checking(UpdateWorker),
    Ready(String),
    Current,
    Unavailable,
}

impl ReleaseState {
    fn poll(&mut self) {
        use std::sync::mpsc::TryRecvError;
        if let Self::Checking(worker) = self {
            *self = match worker.try_recv() {
                Ok(Ok(Some(version))) => Self::Ready(version),
                Ok(Ok(None)) => Self::Current,
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => Self::Unavailable,
                Err(TryRecvError::Empty) => return,
            }
        }
    }
    fn hint(&self) -> String {
        match self {
            Self::Manual => "Відкрити GitHub Releases".into(),
            Self::Checking(_) => "Перевірка оновлень…".into(),
            Self::Ready(version) => format!(
                "Версія {version} готова. Відкрийте програму знову після завершення роботи."
            ),
            Self::Current => "Встановлено актуальну версію".into(),
            Self::Unavailable => "Оновлення недоступне. Можна працювати далі.".into(),
        }
    }
}

struct Studio {
    logo: Option<TextureHandle>,
    status: ReleaseState,
    sizing: Sizing,
    grid: Grid,
    draft: Grid,
    mirror: bool,
    assist: bool,
    anchor: Option<Point>,
    hints: Vec<completion::Hint>,
    pending: Option<Point>,
    preview: Option<(Grid, BTreeSet<Point>)>,
    points: BTreeSet<Point>,
    ink: Ink,
    tool: Tool,
    color: usize,
    zoom: f32,
    pan: Vec2,
    panels: bool,
    materials: bool,
    last: Option<Pos2>,
}
impl Studio {
    fn new() -> Self {
        let grid = Grid::uniform(9, 4, 4);
        let points = grid.points();
        let mut ink = Ink::default();
        for &(x, y) in &points {
            let column = x * 3 / HALF;
            if column > 33 {
                continue;
            }
            let d = ((column - 3).rem_euclid(12) - 6).abs() + (y - 12).abs();
            let c = match d {
                0..=3 => 0,
                4..=6 => 1,
                7..=9 => 6,
                _ if y == 0 || y == 24 => 2,
                _ => 7,
            };
            ink.colors.insert((x, y), c);
        }
        let anchor = (11 * HALF, 12);
        let hints = completion::suggest(&points, &ink.colors, grid.bounds().0, anchor);
        Self {
            assist: true,
            anchor: Some(anchor),
            hints,
            pending: None,
            logo: None,
            status: ReleaseState::Manual,
            sizing: Sizing {
                mesh: Sample { x: 120, y: 90 },
                loom: Sample { x: 15, y: 20 },
                target: 3600,
                clasp: 200,
            },
            grid: grid.clone(),
            draft: grid,
            mirror: false,
            preview: None,
            points,
            ink,
            tool: Tool::Draw,
            color: 0,
            zoom: 1.,
            pan: Vec2::ZERO,
            panels: true,
            materials: false,
            last: None,
        }
    }
    fn refresh(&mut self) {
        self.hints.clear();
        if self.assist
            && self.grid == self.draft
            && let Some(p) = self.anchor
        {
            self.hints =
                completion::suggest(&self.points, &self.ink.colors, self.grid.bounds().0, p);
        }
    }
    fn accept(&mut self) {
        if let Some(hint) = self.hints.first() {
            hint.apply(&mut self.ink);
            self.anchor = hint.next;
            self.refresh();
        }
    }
    fn undo(&mut self) {
        self.clear_suggestions();
        self.ink.undo();
    }
    fn clear_suggestions(&mut self) {
        self.anchor = None;
        self.hints.clear();
        self.pending = None;
    }
    fn hint_bar(&mut self, ui: &mut Ui) {
        let compact = ui.available_width() < 530.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            if let Some(h) = self.hints.first() {
                use completion::Kind;
                let title = match h.kind {
                    Kind::Right => "Повтор вправо",
                    Kind::Left => "Повтор вліво",
                    Kind::Mirror => "Симетрія",
                };
                ui.label(
                    bold(
                        &format!("{title}  +{}", h.colors.len()),
                        if compact { 12. } else { 14. },
                    )
                    .color(DARK),
                );
                if ui
                    .add(
                        Button::new(
                            RichText::new(if compact {
                                "Tab"
                            } else {
                                "Прийняти  Tab"
                            })
                            .color(Color32::WHITE),
                        )
                        .fill(WINE),
                    )
                    .on_hover_text("Зафарбувати підсвічені бісерини")
                    .clicked()
                {
                    self.accept();
                } else if self.hints.len() > 1
                    && ui
                        .button("Інша")
                        .on_hover_text("Змінити підказку")
                        .clicked()
                {
                    self.hints.rotate_left(1);
                } else if ui.button("Esc").on_hover_text("Сховати підказку").clicked()
                {
                    self.hints.clear();
                }
            } else {
                if ui
                    .button("Підказати")
                    .on_hover_text("Ctrl+Пробіл")
                    .clicked()
                {
                    self.refresh();
                }
                ui.label(
                    RichText::new(if compact {
                        "Повторіть фрагмент двічі"
                    } else {
                        "Намалюйте два повтори або половину орнаменту"
                    })
                    .size(12.)
                    .color(MUTED),
                );
            }
        });
    }
    fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }
    fn zoom_by(&mut self, factor: f32, anchor: Vec2) {
        let next = (self.zoom * factor).clamp(0.25, 20.);
        self.pan = anchor + (self.pan - anchor) * (next / self.zoom);
        self.zoom = next;
    }
    fn settings(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.materials, false, "Схема");
            ui.selectable_value(&mut self.materials, true, "Матеріали");
        });
        ui.separator();
        if self.materials {
            for (i, c) in COLORS.iter().enumerate() {
                let n = self.ink.colors.values().filter(|&&v| v == i).count();
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(19.), Sense::hover());
                    ui.painter()
                        .circle(rect.center(), 8., *c, Stroke::new(1., LINE));
                    ui.monospace(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()));
                    ui.label(format!("{n} шт."));
                });
            }
            ui.label(format!(
                "Порожніх місць   {}",
                self.points.len() - self.ink.colors.len()
            ));
            return;
        }
        ui.add_space(4.);
        ui.label(bold("Конструкція", 17.));
        ui.horizontal(|ui| {
            if ui
                .selectable_label(matches!(self.draft, Grid::Tiers(..)), "Силянка")
                .clicked()
                && !matches!(self.draft, Grid::Tiers(..))
            {
                self.draft =
                    Grid::Tiers(9, vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)]);
            }
            if ui
                .selectable_label(matches!(self.draft, Grid::Loom(..)), "Гердан")
                .clicked()
                && !matches!(self.draft, Grid::Loom(..))
            {
                self.draft = Grid::Loom(48, 18);
            }
        });
        egui::Grid::new("parameters").num_columns(2).show(ui, |ui| {
            let mut field = |name: &str, n: &mut i32, max, min| {
                ui.label(name);
                ui.add(DragValue::new(n).range(min..=max));
                ui.end_row();
            };
            match &mut self.draft {
                Grid::Tiers(w, _) => {
                    field("Ромбів у ряду", w, 60, 1);
                }
                Grid::Loom(w, h) => {
                    field("Стовпців", w, 300, 1);
                    field("Рядів", h, 300, 1);
                }
            }
        });
        if let Grid::Tiers(_, rows) = &mut self.draft {
            if ui.button("Зразок   5×5  /  7×7  /  9×9").clicked() {
                *rows = vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)];
            }
            let mut remove = None;
            let can_remove = rows.len() > 1;
            ui.add_space(3.);
            egui::Grid::new("tiers")
                .min_col_width(18.)
                .spacing([8., 6.])
                .show(ui, |ui| {
                    for (title, hint) in [
                        ("Ярус", "Порядок згори вниз"),
                        ("Ромб", "Розмір на сітці"),
                        ("Бік", "Бісерин на стороні разом із вершинами"),
                        (
                            "Перехід",
                            "Додаткові бісерини перед ярусом. 0 означає спільну вершину.",
                        ),
                    ] {
                        ui.label(RichText::new(title).size(12.).color(MUTED))
                            .on_hover_text(hint);
                    }
                    ui.end_row();
                    for (i, tier) in rows.iter_mut().enumerate() {
                        ui.label(bold(&(i + 1).to_string(), 14.));
                        ComboBox::from_id_salt(("size", i))
                            .width(70.)
                            .selected_text(format!("{0}×{0}", tier.size))
                            .show_ui(ui, |ui| {
                                for n in (3..=19).step_by(2) {
                                    ui.selectable_value(&mut tier.size, n, format!("{n}×{n}"));
                                }
                            });
                        ui.label((tier.size / 2 + 1).to_string())
                            .on_hover_text("Бісерин на стороні разом із вершинами");
                        if i == 0 {
                            ui.weak("—");
                        } else {
                            ui.add(DragValue::new(&mut tier.bridge).range(0..=100))
                                .on_hover_text(
                                    "Кількість бісерин у вертикальній низці перед цим ярусом",
                                );
                        }
                        if can_remove
                            && ui
                                .small_button("×")
                                .on_hover_text("Видалити ярус")
                                .clicked()
                        {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
            if let Some(i) = remove {
                rows.remove(i);
                if let Some(t) = rows.first_mut() {
                    t.bridge = 0;
                }
            }
            if ui
                .add_enabled(rows.len() < 12, Button::new("+ Додати ярус"))
                .clicked()
            {
                rows.push(Tier::new(rows.last().map_or(5, |t| t.size), 0));
            }
        }
        ui.collapsing("Розмір за зразком", |ui| {
            self.sizing.show(ui, &mut self.draft)
        });
        if self.draft != self.grid && ui.button("Повернутися до малюнка").clicked()
        {
            self.draft.clone_from(&self.grid);
        }
        ui.label(
            RichText::new("Нова сітка очистить малюнок")
                .size(12.)
                .color(MUTED),
        );
        if ui
            .add_sized(
                [ui.available_width(), 36.],
                Button::new(bold("Створити порожню сітку", 14.).color(Color32::WHITE))
                    .fill(WINE)
                    .corner_radius(8.),
            )
            .clicked()
        {
            self.grid = self.draft.clone();
            self.points = self.grid.points();
            self.clear_suggestions();
            self.ink = Ink::default();
            self.fit();
        }
        ui.separator();

        ui.strong(format!(
            "Зафарбовано {} із {}",
            self.ink.colors.len(),
            self.points.len()
        ));
        ui.small("Колесо — масштаб. Пробіл і перетягування — рух схеми.");
    }
    fn show(&mut self, ui: &mut Ui) {
        self.status.poll();
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
                if self.hints.is_empty() {
                    self.panels = !self.panels;
                } else {
                    self.accept();
                }
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.hints.clear();
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Space)) {
                self.assist = true;
                self.refresh();
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.undo();
            }
        }
        Panel::top("header")
            .exact_size(60.)
            .frame(
                Frame::NONE
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.image((logo.id(), Vec2::splat(34.)));
                    }
                    ui.label(bold("Бісер ОК", 20.).color(DARK));
                    ui.separator();
                    ui.label(match self.draft {
                        Grid::Tiers(..) => "Силянка",
                        Grid::Loom(..) => "Гердан",
                    });
                    if ui.button("Скасувати").on_hover_text("Ctrl+Z").clicked() {
                        self.undo();
                    }
                    ui.toggle_value(&mut self.panels, "Панелі")
                        .on_hover_text("Tab");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.hyperlink_to(
                            format!("v{}", env!("CARGO_PKG_VERSION")),
                            "https://github.com/OlexiyOdarchuk/biserok/releases",
                        )
                        .on_hover_text(self.status.hint());
                        if matches!(self.status, ReleaseState::Ready(_)) {
                            ui.strong("Є оновлення").on_hover_text(self.status.hint());
                        } else {
                            ui.small("Прототип · без збереження");
                        }
                    });
                });
            });
        Panel::bottom("palette")
            .exact_size(64.)
            .frame(
                Frame::NONE
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(bold("Палітра", 14.));
                    for (i, c) in COLORS.iter().enumerate() {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
                        let p = ui.painter();
                        p.circle(
                            rect.center(),
                            12.,
                            *c,
                            Stroke::new(1., Color32::from_black_alpha(40)),
                        );
                        p.circle_filled(rect.center(), 3., Color32::from_black_alpha(56));
                        p.circle_filled(
                            rect.center() - vec2(4., 5.),
                            2.,
                            Color32::from_white_alpha(100),
                        );
                        if self.color == i || response.hovered() {
                            p.circle_stroke(rect.center(), 16., Stroke::new(2., WINE));
                        }
                        if response.clicked() {
                            self.color = i;
                            self.tool = Tool::Draw;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Підігнати").clicked() {
                            self.fit();
                        }
                        if ui.button("+").clicked() {
                            self.zoom_by(1.2, Vec2::ZERO);
                        }
                        ui.monospace(format!("{:.0}%", self.zoom * 100.));
                        if ui.button("−").clicked() {
                            self.zoom_by(1. / 1.2, Vec2::ZERO);
                        }
                    });
                });
            });
        if self.panels {
            Panel::left("tools")
                .exact_size(96.)
                .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(8))
                .show(ui, |ui| {
                    ui.add_space(8.);
                    for (tool, label) in [
                        (Tool::Draw, "Олівець"),
                        (Tool::Erase, "Гумка"),
                        (Tool::Pick, "Піпетка"),
                        (Tool::Pan, "Рука"),
                    ] {
                        if theme::tool(ui, tool, self.tool == tool, label).clicked() {
                            self.tool = tool;
                        }
                    }
                    ui.separator();
                    ui.toggle_value(&mut self.mirror, RichText::new("Дзеркало").size(12.))
                        .on_hover_text("Повторювати штрих симетрично зліва й справа");
                    if ui
                        .toggle_value(&mut self.assist, RichText::new("Підказки").size(12.))
                        .on_hover_text("Продовження візерунка та симетрія")
                        .changed()
                    {
                        self.refresh();
                    }
                });
            Panel::right("sidebar")
                .exact_size(282.)
                .frame(Frame::NONE.fill(Color32::WHITE).inner_margin(14))
                .show(ui, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.settings(ui));
                });
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(PAPER))
            .show(ui, |ui| {
                if self.grid != self.draft {
                    self.hints.clear();
                } else if self.assist {
                    Frame::NONE
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| self.hint_bar(ui));
                }
                self.canvas(ui);
            });
    }
    fn canvas(&mut self, ui: &mut Ui) {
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
        let preview = self.grid != self.draft;
        let grid = if preview { &self.draft } else { &self.grid };
        if preview && self.preview.as_ref().is_none_or(|(g, _)| g != grid) {
            self.preview = Some((grid.clone(), grid.points()));
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
        }
        let points = if preview {
            self.preview.as_ref().map_or(&self.points, |(_, p)| p)
        } else {
            &self.points
        };
        let (width, height) = grid.bounds();
        let (sx, ratio) = match grid {
            Grid::Tiers(..) => (3. / HALF as f32, 1.),
            Grid::Loom(..) => (1., 0.82),
        };
        let size = vec2(width as f32 * sx, height as f32 * ratio);
        if preview {
            painter.text(
                rect.left_top() + vec2(10., 6.),
                Align2::LEFT_TOP,
                "Перегляд · Створіть сітку для малювання",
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
        if pointer.is_some() {
            self.hints.clear();
        }
        let mut picked = None;
        let mut nearest = f32::INFINITY;
        for &point @ (x, y) in points {
            let pos = origin + vec2(x as f32 * sx, y as f32 * ratio) * step;
            if !rect.expand(radius).contains(pos) {
                continue;
            }
            if let Some(end) = pointer {
                let start = self.last.unwrap_or(end);
                let segment = end - start;
                let t =
                    ((pos - start).dot(segment) / segment.length_sq().max(0.0001)).clamp(0., 1.);
                if pos.distance(start + t * segment) <= radius {
                    if self.tool == Tool::Draw && pos.distance_sq(end) < nearest {
                        self.pending = Some(point);
                        nearest = pos.distance_sq(end);
                    }
                    match self.tool {
                        Tool::Draw => self.ink.stroke(point, Some(self.color), width, self.mirror),
                        Tool::Erase => self.ink.stroke(point, None, width, self.mirror),
                        Tool::Pick => picked = self.ink.colors.get(&point).copied(),
                        Tool::Pan => {}
                    }
                }
            }
            let ghost = self
                .hints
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
            let color = if preview {
                Some(Color32::from_rgb(211, 170, 167))
            } else {
                self.ink
                    .colors
                    .get(&point)
                    .and_then(|&i| COLORS.get(i))
                    .copied()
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
        if let Some(i) = picked {
            self.color = i;
            self.tool = Tool::Draw;
        }
        self.last = pointer;
        if !ui.input(|i| i.pointer.primary_down()) {
            self.ink.finish();
            if let Some(p) = self.pending.take() {
                self.anchor = Some(p);
                self.refresh();
                ui.ctx().request_repaint();
            }
            self.last = None;
        }
    }
}
impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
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
    let edited = studio.ink.colors.clone();
    studio.ink.undo();
    assert_ne!(edited, studio.ink.colors);
    assert_eq!(studio.ink.colors, Studio::new().ink.colors);
}

#[test]
fn update_state_handles_slow_and_disconnected_worker() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut status = ReleaseState::Checking(rx);
    status.poll();
    assert!(matches!(status, ReleaseState::Checking(_)));
    drop(tx);
    status.poll();
    assert!(matches!(status, ReleaseState::Unavailable));

    let (tx, rx) = std::sync::mpsc::channel();
    let mut status = ReleaseState::Checking(rx);
    assert!(tx.send(Ok(Some(String::from("1.2.3")))).is_ok());
    status.poll();
    status.poll();
    assert!(matches!(status,ReleaseState::Ready(ref v) if v=="1.2.3"));
}

#[test]
fn demo_accept_dismiss_and_undo_with_keyboard() {
    let ctx = Context::default();
    theme::setup(&ctx);
    let mut studio = Studio::new();
    let original = studio.ink.colors.clone();
    assert!(original.len() < studio.points.len());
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
    assert!(studio.hints.is_empty());
    assert_eq!(studio.ink.colors, original);
    key(&mut studio, Key::Space, Modifiers::COMMAND);
    assert_eq!(
        studio.hints.first().map(|h| h.kind),
        Some(completion::Kind::Right)
    );
    key(&mut studio, Key::Tab, Modifiers::NONE);
    assert!(studio.panels);
    assert!(studio.ink.colors.len() > original.len());
    key(&mut studio, Key::Z, Modifiers::COMMAND);
    assert_eq!(studio.ink.colors, original);
    assert!(studio.hints.is_empty());
}
