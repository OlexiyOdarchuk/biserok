use super::*;

#[test]
fn shared_vertices_are_unique() {
    assert_eq!(Grid::Mesh(1, 1, 3).points().len(), 8);
    assert_eq!(Grid::Mesh(2, 1, 3).points().len(), 15);
    assert_eq!(Grid::Mesh(2, 2, 3).points().len(), 28);
}

#[test]
fn counts_match_independent_formula() {
    for w in 1..10 {
        for h in 1..6 {
            for side in 2..8 {
                let n = 4 * (side - 1) * w * h - (w - 1) * h - (h - 1) * w;
                assert_eq!(Grid::Mesh(w, h, side).points().len(), n as usize);
            }
            assert_eq!(Grid::Loom(w, h).points().len(), (w * h) as usize);
        }
    }
}

#[test]
fn invalid_parameters_are_rejected() {
    for grid in [
        Grid::Mesh(0, 2, 3),
        Grid::Mesh(1, 2, 1),
        Grid::Loom(2, 0),
        Grid::Loom(i32::MAX, 2),
    ] {
        assert!(grid.points().is_empty());
    }
}

#[test]
fn one_stroke_undo_restores_original() {
    let mut ink = Ink::default();
    ink.paint((1, 1), Some(3));
    ink.paint((1, 1), Some(4));
    ink.paint((2, 1), Some(2));
    ink.finish();
    ink.paint((1, 1), None);
    ink.finish();
    ink.undo();
    assert_eq!(ink.colors.get(&(1, 1)), Some(&4));
    ink.undo();
    assert!(ink.colors.is_empty());
}

#[test]
fn fitting_clasp_and_neighboring_sizes() {
    assert_eq!(fit(3600, 200, 120), Some((28, 29)));
    assert_eq!(fit(2010, 0, 20), Some((100, 101)));
    assert_eq!(fit(2000, 0, 20), Some((100, 100)));
    assert_eq!(fit(10, 0, 20), Some((1, 1)));
    assert_eq!(fit(10, 10, 20), None);
    assert_eq!(fit(10, 11, 20), None);
    assert_eq!(fit(10, 0, 0), None);
    assert_eq!(fit(10, -1, 20), None);
}

#[test]
fn size_uses_calibrated_axes_and_adds_clasp_once() {
    assert_eq!(Grid::Loom(20, 100).dimensions(15, 20, 0), (300, 2000));
    assert_eq!(Grid::Mesh(28, 4, 4).dimensions(120, 90, 200), (3560, 360));
    assert_eq!(Grid::Loom(20, 100).dimensions(15, 20, 200), (300, 2200));
}
