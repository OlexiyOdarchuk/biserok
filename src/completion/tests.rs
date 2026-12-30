use super::*;
use crate::pattern::{Grid, HALF, Ink, Tier};
fn row(values: &[usize]) -> Colors {
    values
        .iter()
        .enumerate()
        .map(|(x, &v)| ((x as i32, 0), v))
        .collect()
}

#[test]
fn repeats_both_ways_and_keeps_existing_colors() {
    let grid = Grid::Loom(9, 1);
    let p = grid.points();
    let mut colors = row(&[2, 4, 2, 4]);
    colors.insert((5, 0), 1);
    let h = suggest(&p, &colors, 8, (3, 0));
    assert_eq!(h[0].colors, Colors::from([((4, 0), 2)]));
    let colors = Colors::from([((3, 0), 2), ((4, 0), 4), ((5, 0), 2), ((6, 0), 4)]);
    let h = suggest(&p, &colors, 8, (3, 0));
    assert_eq!(h[0].colors, Colors::from([((1, 0), 2), ((2, 0), 4)]));
}
#[test]
fn ignores_coincidences_and_clips_at_edges() {
    let p = Grid::Loom(5, 1).points();
    for sequence in [&[1, 1][..], &[1, 2, 1], &[1, 2, 2, 1], &[1, 2, 1, 2, 1]] {
        assert!(
            suggest(&p, &row(sequence), 4, (sequence.len() as i32 - 1, 0))
                .iter()
                .all(|h| h.kind == Kind::Mirror)
        );
    }
    let h = suggest(&p, &row(&[1, 2, 1, 2]), 4, (3, 0));
    assert_eq!(h[0].colors, Colors::from([((4, 0), 1)]));
    assert!(
        suggest(&p, &row(&[2, 2, 2]), 4, (2, 0))
            .iter()
            .any(|h| h.kind == Kind::Right)
    );
}

#[test]
fn whole_tile_includes_only_confirmed_neighbors() {
    let p = Grid::Loom(6, 3).points();
    let mut c = row(&[0, 1, 0, 1]);
    c.extend([((0, 1), 2), ((2, 1), 2), ((0, 2), 3), ((2, 2), 4)]);
    let h = suggest(&p, &c, 5, (3, 0));
    assert_eq!(
        h[0].colors,
        Colors::from([((4, 0), 0), ((5, 0), 1), ((4, 1), 2)])
    );
}
#[test]
fn symmetric_completion_uses_empty_slots_and_is_undoable() {
    let p = Grid::Loom(7, 1).points();
    let mut ink = Ink::default();
    ink.colors.extend(row(&[4, 3, 1, 2]));
    ink.colors.insert((5, 0), 0);
    let original = ink.colors.clone();
    let h = suggest(&p, &ink.colors, 6, (1, 0));
    assert_eq!(h[0].kind, Kind::Mirror);
    assert_eq!(h[0].colors, Colors::from([((4, 0), 1), ((6, 0), 4)]));
    assert_eq!(ink.colors, original);
    h[0].apply(&mut ink);
    assert_eq!(ink.colors.len(), 7);
    ink.undo();
    assert_eq!(ink.colors, original);
}
#[test]
fn real_mesh_repeats_across_bridges_without_inventing_beads() {
    let g = Grid::Tiers(6, vec![Tier::new(5, 0), Tier::new(9, 3)]);
    let p = g.points();
    let c = Colors::from([
        ((HALF, 5), 1),
        ((3 * HALF, 5), 2),
        ((5 * HALF, 5), 1),
        ((7 * HALF, 5), 2),
    ]);
    let h = suggest(&p, &c, g.bounds().0, (7 * HALF, 5));
    assert_eq!(
        h[0].colors,
        Colors::from([((9 * HALF, 5), 1), ((11 * HALF, 5), 2)])
    );
    for hint in h {
        assert!(
            hint.colors
                .keys()
                .all(|q| p.contains(q) && !c.contains_key(q))
        );
    }
}

#[test]
fn finishing_center_still_offers_the_unpainted_half() {
    let points = Grid::Loom(7, 1).points();
    let h = suggest(&points, &row(&[1, 2, 3, 4]), 6, (3, 0));
    assert_eq!(h.len(), 1);
    assert_eq!(
        h[0].colors,
        Colors::from([((4, 0), 3), ((5, 0), 2), ((6, 0), 1)])
    );
}

#[test]
fn mirror_is_available_even_after_crossing_the_center() {
    let points = Grid::Loom(8, 1).points();
    let h = suggest(&points, &row(&[1, 2, 1, 2, 1]), 7, (4, 0));
    assert!(
        h.iter()
            .any(|hint| hint.kind == Kind::Mirror && hint.colors.len() == 3)
    );
}
