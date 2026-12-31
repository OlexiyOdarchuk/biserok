//! Quantities are counts of painted positions. Round reserves up per color.
use crate::editor::Editor;
pub fn counts(editor: &Editor) -> [usize; 24] {
    let mut counts = [0; 24];
    for &color in editor.colors().values() {
        if let Some(n) = counts.get_mut(color) {
            *n += 1;
        }
    }
    counts
}

pub fn reserved(count: usize, percent: u8) -> usize {
    count + (count * usize::from(percent)).div_ceil(100)
}
pub fn list(editor: &Editor, reserve: u8) -> String {
    let mut lines = vec![format!(
        "Колір\tHEX\tАртикул\tНа схему\tІз запасом {reserve}%"
    )];
    let mut total = 0;
    for (i, (n, swatch)) in counts(editor)
        .into_iter()
        .zip(&editor.palette().0)
        .enumerate()
    {
        if n == 0 {
            continue;
        }
        let [r, g, b] = swatch.rgb;
        let letter = char::from(b'A' + i as u8);
        let amount = reserved(n, reserve);
        total += amount;
        lines.push(format!(
            "{letter}\t#{r:02X}{g:02X}{b:02X}\t{}\t{n}\t{amount}",
            swatch.code
        ));
    }
    lines.push(format!("Разом\t\t\t{}\t{total}", editor.colors().len()));
    lines.join("\n")
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{palette::Swatch, pattern::Grid};
    #[test]
    fn shopping_list_rounds_each_color_up_and_skips_empty_slots() {
        let mut e = Editor::demo();
        e.draft = Grid::Free(12, 1);
        e.create();
        e.set_swatch(
            1,
            Swatch {
                code: "Ч-25".into(),
                rgb: [20, 10, 255],
            },
        );
        e.stroke((0..10).map(|x| (x, 0)), Some(0), None);
        e.stroke([(10, 0)], Some(1), None);
        let text = list(&e, 10);
        assert_eq!(
            text,
            "Колір\tHEX\tАртикул\tНа схему\tІз запасом 10%\nA\t#963451\t\t10\t11\nB\t#140AFF\tЧ-25\t1\t2\nРазом\t\t\t11\t13"
        );
        assert!(list(&e, 0).ends_with("11\t11"));
    }
}
