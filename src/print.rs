//! Landscape A4 sheets, with a shared key for the entire drawing.
use crate::{
    editor::Editor,
    layout::Layout,
    pattern::{Grid, Point},
    project::PALETTE,
};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};
use ttf_parser::{Face, OutlineBuilder};

type Sheets = BTreeMap<(usize, usize), Vec<(Point, f32, f32)>>;
fn tiles(grid: &Grid, points: &BTreeSet<Point>) -> Sheets {
    let layout = Layout::new(grid, false);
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
fn legend(editor: &Editor) -> [usize; 8] {
    let mut counts = [0; 8];
    for &color in editor.colors().values() {
        if let Some(n) = counts.get_mut(color) {
            *n += 1;
        }
    }
    counts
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
fn bead(c: &mut Content, x: f32, y: f32, color: Option<usize>) {
    let rgb = color
        .and_then(|i| PALETTE.get(i))
        .copied()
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
pub fn render(e: &Editor) -> io::Result<Vec<u8>> {
    let font = Face::parse(include_bytes!("../assets/fonts/NotoSans-Bold.ttf"), 0)
        .map_err(|_| io::Error::other("Недоступний шрифт"))?;
    let sheets = tiles(e.grid(), e.points());
    let n = sheets.len() as i32;
    let counts = legend(e);
    let mut pdf = Pdf::new();
    let pages = Ref::new(2);
    let page_id = |i: i32| Ref::new(4 + i * 2);
    pdf.catalog(Ref::new(1)).pages(pages);
    pdf.pages(pages).kids((0..n).map(page_id)).count(n);
    pdf.type1_font(Ref::new(3))
        .base_font(Name(b"Helvetica-Bold"));
    for (i, ((row, col), points)) in sheets.into_iter().enumerate() {
        let stream = Ref::new(5 + i as i32 * 2);
        let mut page = pdf.page(page_id(i as i32));
        page.media_box(Rect::new(0., 0., 842., 595.))
            .parent(pages)
            .contents(stream);
        page.resources().fonts().pair(Name(b"F"), Ref::new(3));
        page.finish();
        let mut c = Content::new();
        heading(&mut c, &font, 32., 554., 18., "БісерОК");
        heading(
            &mut c,
            &font,
            505.,
            555.,
            11.,
            &format!(
                "Аркуш {} з {n}     /     ряд {}     стовпець {}",
                i + 1,
                row + 1,
                col + 1
            ),
        );
        for (p, x, y) in points {
            bead(&mut c, x, y, e.colors().get(&p).copied());
        }
        heading(
            &mut c,
            &font,
            32.,
            78.,
            11.,
            &format!(
                "Уся схема   /   {} бісерин     •     Порожнє коло — без кольору",
                e.colors().len()
            ),
        );
        for (j, ([r, g, b], count)) in PALETTE.into_iter().zip(counts).enumerate() {
            let x = 40. + (j % 4) as f32 * 195.;
            let y = 54. - (j / 4) as f32 * 22.;
            bead(&mut c, x, y, Some(j));
            c.set_fill_rgb(0.1, 0.1, 0.1);
            label(
                &mut c,
                x + 12.,
                y - 3.,
                10.,
                &format!("#{r:02X}{g:02X}{b:02X}    x {count}"),
            );
        }
        pdf.stream(stream, &c.finish());
    }
    Ok(pdf.finish())
}
#[cfg(test)]
mod tests {
    use super::*;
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
    fn demo_pdf_has_legend_and_correct_count() -> Result<(), Box<dyn std::error::Error>> {
        let e = Editor::demo();
        let counts = legend(&e);
        assert_eq!(counts.iter().sum::<usize>(), 230);
        let bytes = render(&e)?;
        assert!(bytes.starts_with(b"%PDF-"));
        if let Some(path) = std::env::var_os("BISER_TEST_PDF") {
            std::fs::write(path, bytes)?;
        }
        Ok(())
    }
}
