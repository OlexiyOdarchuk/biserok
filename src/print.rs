//! Landscape A4 sheets, with a shared key for the entire drawing.
use crate::{
    editor::Editor,
    layout::Layout,
    pattern::{Grid, Point},
};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};
use ttf_parser::{Face, OutlineBuilder};

type Sheets = BTreeMap<(usize, usize), Vec<(Point, f32, f32)>>;
fn tiles(grid: &Grid, points: &BTreeSet<Point>) -> Sheets {
    let layout = Layout::drawing(grid, false, points);
    let (w, h) = layout.size();
    let scale = match grid {
        Grid::Tiers(_, rows) if rows.iter().all(|t| t.size <= 15) => {
            (762. / w).min(402. / h).clamp(14., 18.)
        }
        _ => 18.,
    };
    let mut sheets = Sheets::new();
    for &p in points {
        let (x, y) = layout.place(p);
        let x = x * scale + (762. - w * scale).max(0.) / 2.;
        let y = y * scale + (402. - h * scale).max(0.) / 2.;
        sheets
            .entry(((y / 414.) as usize, (x / 774.) as usize))
            .or_default()
            .push((p, 40. + x % 774., 522. - y % 414.));
    }
    sheets
}
// Outline the Ukrainian headings so they print without installed fonts.
struct Outline<'a>(&'a mut Content, f32, f32);
impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
        self.1 = x;
        self.2 = y;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
        self.1 = x;
        self.2 = y;
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.curve_to(
            (self.1 + 2. * a) / 3.,
            (self.2 + 2. * b) / 3.,
            (x + 2. * a) / 3.,
            (y + 2. * b) / 3.,
            x,
            y,
        );
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y);
        self.1 = x;
        self.2 = y;
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}
fn heading(c: &mut Content, font: &Face<'_>, mut x: f32, y: f32, size: f32, label: &str) {
    let s = size / f32::from(font.units_per_em());
    c.set_fill_rgb(0.14, 0.1, 0.12);
    for ch in label.chars() {
        if let Some(g) = font.glyph_index(ch) {
            c.save_state().transform([s, 0., 0., s, x, y]);
            font.outline_glyph(g, &mut Outline(c, 0., 0.));
            c.fill_nonzero().restore_state();
            x += s * f32::from(font.glyph_hor_advance(g).unwrap_or_default());
        }
    }
}
fn label(c: &mut Content, x: f32, y: f32, size: f32, text: &str) {
    c.begin_text()
        .set_font(Name(b"F"), size)
        .next_line(x, y)
        .show(Str(text.as_bytes()))
        .end_text();
}
// Coordinates are already split into sheets. Keep numbering relative to the document.
fn rulers(c: &mut Content, grid: &Grid, points: &[(Point, f32, f32)]) {
    let mut rows = BTreeMap::new();
    let mut columns = BTreeMap::new();
    let mesh = matches!(grid, Grid::Tiers(..));
    for &((x, y), px, py) in points {
        rows.insert(y + 1, py);
        if !mesh {
            columns.insert(x + 1, px);
        }
    }
    c.set_fill_rgb(0.38, 0.29, 0.32);
    for (&number, &y) in &rows {
        label(c, 17., y - 2.5, 7., &number.to_string());
    }
    let (Some((&first, &left)), Some((_, &right)), Some((_, &top)), Some((_, &bottom))) = (
        columns.first_key_value(),
        columns.last_key_value(),
        rows.first_key_value(),
        rows.last_key_value(),
    ) else {
        return;
    };
    let dy = if matches!(grid, Grid::Loom(..)) {
        18. * 0.82
    } else {
        18.
    };
    c.set_stroke_rgb(0.78, 0.74, 0.75).set_line_width(0.5);
    for (&number, &x) in &columns {
        if number % 5 == 0 || (number == first && number % 5 != 4) {
            label(
                c,
                x - 2. * number.to_string().len() as f32,
                top + 8.,
                7.,
                &number.to_string(),
            );
        }
        if number % 5 == 0 && x < right {
            c.move_to(x + 9., top + dy / 2.)
                .line_to(x + 9., bottom - dy / 2.)
                .stroke();
        }
    }
    for (number, y) in rows {
        if number % 5 == 0 && y > bottom {
            c.move_to(left - 9., y - dy / 2.)
                .line_to(right + 9., y - dy / 2.)
                .stroke();
        }
    }
}
fn bead(e: &Editor, c: &mut Content, x: f32, y: f32, color: Option<usize>) {
    let rgb = color
        .and_then(|i| e.palette().0.get(i))
        .map(|s| s.rgb)
        .unwrap_or([255; 3]);
    let [r, g, b] = rgb.map(|v| f32::from(v) / 255.);
    let edge = if color.is_some() { 0.18 } else { 0.7 };
    c.set_fill_rgb(r, g, b)
        .set_stroke_rgb(edge, edge, edge)
        .set_line_width(0.55);
    c.move_to(x - 5.5, y)
        .cubic_to(x - 5.5, y + 7.33, x + 5.5, y + 7.33, x + 5.5, y)
        .cubic_to(x + 5.5, y - 7.33, x - 5.5, y - 7.33, x - 5.5, y)
        .close_fill_nonzero_and_stroke();
    if let Some(i) = color {
        let v = if r * 0.299 + g * 0.587 + b * 0.114 > 0.55 {
            0.
        } else {
            1.
        };
        c.set_fill_rgb(v, v, v);
        label(
            c,
            x - 2.8,
            y - 2.8,
            8.,
            &char::from(b'A' + i as u8).to_string(),
        );
    }
}
#[derive(Default)]
pub struct Options {
    pub title: String,
    pub author: String,
    pub cover: bool,
    pub rows: bool,
    pub order: crate::rows::Order,
    pub rulers: bool,
    pub grams_per_thousand: f32,
}

fn row_lines(e: &Editor, order: crate::rows::Order) -> Vec<String> {
    let mut lines = Vec::new();

    let rows = crate::rows::Rows::new(e);
    for y in 0..rows.len() {
        let runs: Vec<_> = rows
            .at(y, order.right(y))
            .iter()
            .map(crate::rows::Run::label)
            .collect();
        for (i, chunk) in runs.chunks(20).enumerate() {
            let prefix = if i == 0 {
                format!("{} {}", y + 1, if order.right(y) { "<" } else { ">" })
            } else {
                "+".into()
            };
            lines.push(format!("{prefix}   {}", chunk.join("  ")));
        }
    }
    lines
}

fn overview(c: &mut Content, e: &Editor) {
    let layout = Layout::drawing(e.grid(), false, e.points());
    let (w, h) = layout.size();
    let s = (740. / (w + 1.)).min(390. / (h + 1.)).min(25.);
    c.save_state().transform([
        s / 18.,
        0.,
        0.,
        s / 18.,
        421. - w * s / 2.,
        306. + h * s / 2.,
    ]);
    for &p in e.points() {
        let (x, y) = layout.place(p);
        if !matches!(e.grid(), Grid::Free(..)) || e.colors().contains_key(&p) {
            bead(e, c, x * 18., -y * 18., e.colors().get(&p).copied());
        }
    }
    c.restore_state();
}

fn draw_key(e: &Editor, font: &Face<'_>, c: &mut Content, counts: [usize; 24], options: &Options) {
    for (j, (swatch, count)) in e.palette().0.iter().zip(counts).enumerate() {
        let [r, g, b] = swatch.rgb;
        let x = 35. + (j % 6) as f32 * 130.;
        let y = 76. - (j / 6) as f32 * 16.;
        bead(e, c, x, y, Some(j));
        c.set_fill_rgb(0.1, 0.1, 0.1);
        let weight = if options.grams_per_thousand > 0. {
            format!(
                "   ~{:.2} g",
                count as f32 * options.grams_per_thousand / 1000.
            )
        } else {
            String::new()
        };
        let text = format!("#{r:02X}{g:02X}{b:02X}    x {count}{weight}");
        let size = (110. / (text.len() as f32 * 0.56)).min(8.);
        label(
            c,
            x + 9.,
            if swatch.code.is_empty() {
                y - 3.
            } else {
                y + 0.5
            },
            size,
            &text,
        );
        if !swatch.code.is_empty() {
            let units: f32 = swatch
                .code
                .chars()
                .filter_map(|ch| font.glyph_index(ch))
                .filter_map(|g| font.glyph_hor_advance(g))
                .map(f32::from)
                .sum();
            let size = (110. * f32::from(font.units_per_em()) / units.max(1.)).min(6.5);
            heading(c, font, x + 9., y - 6.5, size, &swatch.code);
        }
    }
}
fn add_page(pdf: &mut Pdf, i: i32, c: Content) {
    let stream = Ref::new(5 + i * 2);
    let mut page = pdf.page(Ref::new(4 + i * 2));
    page.media_box(Rect::new(0., 0., 842., 595.))
        .parent(Ref::new(2))
        .contents(stream);
    page.resources().fonts().pair(Name(b"F"), Ref::new(3));
    page.finish();
    pdf.stream(stream, &c.finish());
}
pub fn render(e: &Editor, options: &Options) -> io::Result<Vec<u8>> {
    let font = Face::parse(include_bytes!("../assets/fonts/NotoSans-Bold.ttf"), 0)
        .map_err(|_| io::Error::other("Недоступний шрифт"))?;
    let sheets = tiles(e.grid(), e.points());
    let n = sheets.len() as i32;
    let counts = crate::materials::counts(e);
    let mut pdf = Pdf::new();
    let pages = Ref::new(2);
    let page_id = |i: i32| Ref::new(4 + i * 2);
    pdf.catalog(Ref::new(1)).pages(pages);
    let lines = if options.rows {
        row_lines(e, options.order)
    } else {
        vec![]
    };
    let first = i32::from(options.cover);
    let total = first + n + lines.len().div_ceil(25) as i32;
    pdf.pages(pages).kids((0..total).map(page_id)).count(total);
    pdf.type1_font(Ref::new(3))
        .base_font(Name(b"Helvetica-Bold"));
    let title = if options.title.trim().is_empty() {
        "БісерОК"
    } else {
        &options.title
    };
    for i in 0..first + n {
        let mut c = Content::new();
        heading(&mut c, &font, 32., 554., 14., title);
        heading(&mut c, &font, 32., 539., 9., &options.author);
        if i < first {
            heading(&mut c, &font, 505., 555., 11., "Огляд схеми");
            overview(&mut c, e);
        } else if let Some(((row, col), points)) = sheets.iter().nth((i - first) as usize) {
            heading(
                &mut c,
                &font,
                505.,
                555.,
                11.,
                &format!(
                    "Аркуш {} з {n}     /     ряд {}     стовпець {}",
                    i - first + 1,
                    row + 1,
                    col + 1
                ),
            );
            if options.rulers {
                rulers(&mut c, e.grid(), points);
            }
            for &(p, x, y) in points {
                if !matches!(e.grid(), Grid::Free(..)) || e.colors().contains_key(&p) {
                    bead(e, &mut c, x, y, e.colors().get(&p).copied());
                }
            }
        }
        heading(
            &mut c,
            &font,
            32.,
            94.,
            11.,
            &format!(
                "Уся схема   /   {} бісерин     •     Порожнє коло — без кольору",
                e.colors().len()
            ),
        );
        draw_key(e, &font, &mut c, counts, options);
        add_page(&mut pdf, i, c);
    }
    for (j, chunk) in lines.chunks(25).enumerate() {
        let mut c = Content::new();
        heading(&mut c, &font, 32., 550., 14., title);
        heading(
            &mut c,
            &font,
            32.,
            523.,
            11.,
            "Ряди згори вниз. > зліва направо, < справа наліво. A3 — три бісерини A, -2 — два пропуски, + — продовження.",
        );
        for (k, line) in chunk.iter().enumerate() {
            label(&mut c, 32., 499. - k as f32 * 16., 10., line);
        }
        heading(
            &mut c,
            &font,
            32.,
            94.,
            10.,
            &format!("Запис рядів   /   {}", j + 1),
        );
        draw_key(e, &font, &mut c, counts, options);
        add_page(&mut pdf, first + n + j as i32, c);
    }
    Ok(pdf.finish())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbered_tiles_keep_global_indices_on_page_breaks() -> io::Result<()> {
        let mut e = Editor::demo();
        e.draft = Grid::Free(49, 33);
        e.create();
        let bytes = render(
            &e,
            &Options {
                rulers: true,
                ..Options::default()
            },
        )?;
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("(33) Tj"));
        assert!(text.contains("(45) Tj"));
        assert!(!text.contains("(50) Tj"));
        let plain = render(&e, &Options::default())?;
        assert!(!String::from_utf8_lossy(&plain).contains("(33) Tj"));
        Ok(())
    }
    #[test]
    fn loom_runs_keep_empty_cells_and_restart_each_row() {
        let mut e = Editor::demo();
        e.draft = Grid::Loom(5, 2);
        e.create();
        e.stroke([(0, 0), (1, 0), (4, 0)], Some(2), None);
        assert_eq!(
            row_lines(&e, Default::default()),
            ["1 >   C2  -2  C1", "2 >   -5"]
        );
        assert_eq!(row_lines(&Editor::demo(), Default::default()).len(), 25);
    }
    #[test]
    fn printed_rows_follow_reading_order_and_continue_long_sequences() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(21, 2);
        e.create();
        e.stroke([(0, 0), (1, 0)], Some(1), None);
        for i in 0..21 {
            e.stroke([(i, 1)], Some(i as usize % 2), None);
        }
        let order = crate::rows::Order {
            reverse: true,
            alternate: true,
        };
        let lines = row_lines(&e, order);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines.first().map(String::as_str), Some("1 <   -19  B2"));
        assert!(lines.get(1).is_some_and(|l| l.starts_with("2 >   A1  B1")));
        assert_eq!(lines.last().map(String::as_str), Some("+   A1"));
        let table = crate::rows::Rows::new(&e).table(order);
        assert!(table.contains("1\tСправа наліво\t-19  B2"));
        assert!(table.contains("2\tЗліва направо\tA1  B1"));
    }
    #[test]
    fn paper_tiles_cover_all_beads_once() {
        for grid in [
            Grid::Loom(300, 300),
            Grid::uniform(60, 12, 10),
            Grid::Loom(1, 1),
        ] {
            let p = grid.points();
            let sheets = tiles(&grid, &p);
            let n: usize = sheets.values().map(Vec::len).sum();
            assert_eq!(n, p.len());
            for sheet in sheets.values() {
                for &(_, x, y) in sheet {
                    assert!((25.0..=817.).contains(&x) && (90.0..=537.).contains(&y));
                }
            }
        }
    }
    #[test]
    fn pdf_uses_material_reference_and_custom_rgb() -> io::Result<()> {
        let mut e = Editor::demo();
        let mut s = crate::palette::Swatch {
            rgb: [17, 34, 51],
            code: String::new(),
        };
        e.set_swatch(0, s.clone());
        let first = render(&e, &Options::default())?;
        assert!(first.windows(7).any(|b| b == b"#112233"));
        s.code = "Б-101".into();
        e.set_swatch(0, s);
        let second = render(&e, &Options::default())?;
        assert!(second.len() > first.len());
        Ok(())
    }
    #[test]
    fn demo_pdf_has_legend_and_correct_count() -> Result<(), Box<dyn std::error::Error>> {
        let e = Editor::demo();
        let counts = crate::materials::counts(&e);
        assert_eq!(counts.iter().sum::<usize>(), 230);
        let bytes = render(
            &e,
            &Options {
                cover: true,
                title: "Силянка".into(),
                author: "Автор".into(),
                grams_per_thousand: 10.,
                ..Options::default()
            },
        )?;
        assert!(bytes.starts_with(b"%PDF-"));
        if let Some(path) = std::env::var_os("BISER_TEST_PDF") {
            std::fs::write(path, bytes)?;
        }
        Ok(())
    }
}
