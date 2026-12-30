use super::theme::WINE;
use crate::pattern::{self, Grid};
use eframe::egui::{self, *};
struct Sample {
    x: i32,
    y: i32,
}
pub(super) struct Sizing {
    mesh: Sample,
    loom: Sample,
    target: i32,
    clasp: i32,
}

impl Default for Sizing {
    fn default() -> Self {
        Self {
            mesh: Sample { x: 120, y: 90 },
            loom: Sample { x: 15, y: 20 },
            target: 3600,
            clasp: 200,
        }
    }
}
impl Sizing {
    pub(super) fn show(&mut self, ui: &mut Ui, grid: &mut Grid) {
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
