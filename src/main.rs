#![warn(clippy::unwrap_used, clippy::expect_used, clippy::clone_on_ref_ptr)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod pattern;
#[cfg(any(test, all(windows, target_arch = "x86_64")))]
mod update;
use eframe::egui::{self, *};
use pattern::{Grid, HALF, Ink, Point, Tier};
use std::collections::BTreeSet;

const WINE: Color32 = Color32::from_rgb(135, 34, 62);
const PAPER: Color32 = Color32::from_rgb(249, 247, 242);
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
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1140., 720.])
            .with_min_inner_size([760., 460.]),
        ..Default::default()
    };
    eframe::run_native(
        "Бісер ОК · Прототип",
        options,
        Box::new(|cc| {
            let mut visuals = Visuals::light();
            visuals.panel_fill = Color32::WHITE;
            visuals.selection.bg_fill = WINE;
            visuals.selection.stroke = Stroke::new(1., Color32::WHITE);
            visuals.override_text_color = None;
            cc.egui_ctx.set_visuals(visuals);
            cc.egui_ctx.global_style_mut(|s| {
                s.spacing.item_spacing = vec2(8., 8.);
                s.spacing.button_padding = vec2(10., 6.);
                s.spacing.interact_size.y = 28.;
            });
            let studio = Studio::new();
            #[cfg(all(windows, target_arch = "x86_64"))]
            let studio = Studio {
                updates: Some(update::windows::start(cc.egui_ctx.clone())),
                status: "Перевірка оновлень…".into(),
                ..studio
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

struct Studio {
    updates: Option<std::sync::mpsc::Receiver<String>>,
    status: String,
    sizing: Sizing,
    grid: Grid,
    draft: Grid,
    mirror: bool,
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
        Self {
            updates: None,
            status: "Відкрити GitHub Releases".into(),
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
                    ui.colored_label(*c, "●");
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
        ui.heading("Конструкція");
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
            if ui.button("Зразок 5×5 → 7×7 → 9×9").clicked() {
                *rows = vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)];
            }
            let mut remove = None;
            let can_remove = rows.len() > 1;
            for (i, tier) in rows.iter_mut().enumerate() {
                if i > 0 {
                    ui.horizontal(|ui| {
                        ui.label("Перехід вниз");
                        ui.add(
                            DragValue::new(&mut tier.bridge)
                                .range(0..=100)
                                .suffix(" біс."),
                        );
                    })
                    .response
                    .on_hover_text("Додаткові бісерини між вершинами. 0 означає спільну вершину.");
                }
                ui.horizontal(|ui| {
                    ui.strong(format!("Ярус {}", i + 1));
                    ComboBox::from_id_salt(("size", i))
                        .width(70.)
                        .selected_text(format!("{0}×{0}", tier.size))
                        .show_ui(ui, |ui| {
                            for n in (3..=19).step_by(2) {
                                ui.selectable_value(&mut tier.size, n, format!("{n}×{n}"));
                            }
                        });
                    if can_remove
                        && ui
                            .small_button("×")
                            .on_hover_text("Видалити ярус")
                            .clicked()
                    {
                        remove = Some(i);
                    }
                });
                ui.small(format!(
                    "Бісерин на стороні з вершинами — {}",
                    tier.size / 2 + 1
                ));
            }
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
        if self.draft != self.grid {
            ui.colored_label(WINE, "Попередній перегляд");
            if ui.button("Повернутися до малюнка").clicked() {
                self.draft = self.grid.clone();
            }
        }
        ui.small("Створення нової сітки очистить малюнок.");
        if ui.button("Створити порожню сітку").clicked() {
            self.grid = self.draft.clone();
            self.points = self.grid.points();
            self.ink = Ink::default();
            self.fit();
        }
        ui.separator();
        ui.label("На полотні");
        ui.strong(format!(
            "{} із {} бісерин",
            self.ink.colors.len(),
            self.points.len()
        ));
        ui.small("Колесо змінює масштаб. Пробіл і перетягування рухають схему.");
    }
    fn show(&mut self, ui: &mut Ui) {
        if let Some(updates) = &self.updates {
            match updates.try_recv() {
                Ok(status) => {
                    self.status = status;
                    self.updates = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.updates = None;
                    self.status = "Перевірка недоступна".into();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(Key::Tab)) {
                self.panels = !self.panels;
            }
            if ui.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                self.ink.undo();
            }
        }
        Panel::top("header").exact_size(50.).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new("Бісер ОК").strong().size(21.).color(WINE));
                ui.separator();
                ui.label(match self.grid {
                    Grid::Tiers(..) => "Силянка",
                    Grid::Loom(..) => "Гердан",
                });
                if ui.button("Скасувати").on_hover_text("Ctrl+Z").clicked() {
                    self.ink.undo();
                }
                ui.toggle_value(&mut self.panels, "Панелі")
                    .on_hover_text("Tab");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.hyperlink_to(
                        format!("v{}", env!("CARGO_PKG_VERSION")),
                        "https://github.com/OlexiyOdarchuk/biserok/releases",
                    )
                    .on_hover_text(&self.status);
                    if self.status.contains("готова") {
                        ui.strong("Є оновлення").on_hover_text(&self.status);
                    } else {
                        ui.small("Прототип · без збереження");
                    }
                });
            });
        });
        Panel::bottom("palette").exact_size(54.).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.strong("Палітра");
                for (i, c) in COLORS.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.), Sense::click());
                    let p = ui.painter();
                    p.circle(rect.center(), 11., *c, Stroke::new(1., Color32::LIGHT_GRAY));
                    if self.color == i || response.hovered() {
                        p.circle_stroke(rect.center(), 14., Stroke::new(2., WINE));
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
            Panel::left("tools").exact_size(104.).show(ui, |ui| {
                ui.add_space(8.);
                for (tool, label) in [
                    (Tool::Draw, "Олівець"),
                    (Tool::Erase, "Гумка"),
                    (Tool::Pick, "Піпетка"),
                    (Tool::Pan, "Рука"),
                ] {
                    ui.selectable_value(&mut self.tool, tool, label);
                }
                ui.separator();
                ui.checkbox(&mut self.mirror, "Дзеркало")
                    .on_hover_text("Повторювати штрих симетрично зліва й справа");
            });
            Panel::right("sidebar").exact_size(255.).show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.settings(ui));
            });
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(PAPER))
            .show(ui, |ui| self.canvas(ui));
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
        let mut picked = None;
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
                    match self.tool {
                        Tool::Draw => self.ink.stroke(point, Some(self.color), width, self.mirror),
                        Tool::Erase => self.ink.stroke(point, None, width, self.mirror),
                        Tool::Pick => picked = self.ink.colors.get(&point).copied(),
                        Tool::Pan => {}
                    }
                }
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
                painter.circle_filled(pos, radius * 0.22, Color32::from_black_alpha(48));
            }
        }
        if let Some(i) = picked {
            self.color = i;
            self.tool = Tool::Draw;
        }
        self.last = pointer;
        if !ui.input(|i| i.pointer.primary_down()) {
            self.ink.finish();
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
