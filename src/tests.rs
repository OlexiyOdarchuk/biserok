use super::*;

#[test]
fn shared_vertices_are_unique() {
    assert_eq!(Grid::uniform(1, 1, 3).points().len(), 8);
    assert_eq!(Grid::uniform(2, 1, 3).points().len(), 15);
    assert_eq!(Grid::uniform(2, 2, 3).points().len(), 28);
}

#[test]
fn counts_match_independent_formula() {
    for w in 1..10 {
        for h in 1..6 {
            for side in 2..8 {
                let n = 4 * (side - 1) * w * h - (w - 1) * h - (h - 1) * w;
                assert_eq!(Grid::uniform(w, h, side).points().len(), n as usize);
            }
            assert_eq!(Grid::Loom(w, h).points().len(), (w * h) as usize);
        }
    }
}

#[test]
fn invalid_parameters_are_rejected() {
    for grid in [
        Grid::uniform(0, 2, 3),
        Grid::uniform(1, 2, 1),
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
    assert_eq!(
        Grid::uniform(28, 4, 4).dimensions(120, 90, 200),
        (3560, 360)
    );
    assert_eq!(Grid::Loom(20, 100).dimensions(15, 20, 200), (300, 2200));
}

#[test]
fn mixed_tiers_share_tips_and_stretch_vertically() {
    let g = Grid::Tiers(2, vec![Tier::new(5, 0), Tier::new(7, 0), Tier::new(9, 0)]);
    let p = g.points();
    assert_eq!(p.len(), (15 + 23 + 31) - 4);
    assert_eq!(g.bounds(), (4 * HALF, 18));
    for y in [0, 4, 10, 18] {
        assert!(p.contains(&(HALF, y)) && p.contains(&(3 * HALF, y)));
    }
    for &(x, y) in &p {
        assert!(p.contains(&(4 * HALF - x, y)));
    }
}

#[test]
fn connectors_count_only_inserted_beads() {
    let g = Grid::Tiers(2, vec![Tier::new(5, 0), Tier::new(7, 3)]);
    let p = g.points();
    assert_eq!(p.len(), 15 + 23 + 6);
    assert_eq!(g.bounds(), (4 * HALF, 14));
    for y in 5..=7 {
        assert_eq!(p.iter().filter(|(_, row)| *row == y).count(), 2);
        assert!(p.contains(&(HALF, y)));
    }
    for t in [Tier::new(6, 0), Tier::new(7, -1), Tier::new(1, 0)] {
        assert!(Grid::Tiers(1, vec![t]).points().is_empty());
    }
}

#[test]
fn mirror_stroke_is_one_action() {
    let mut ink = Ink::default();
    ink.stroke((1, 2), Some(2), 6, true);
    ink.stroke((3, 2), Some(3), 6, true);
    ink.finish();
    assert_eq!(ink.colors.len(), 3);
    assert_eq!(ink.colors.get(&(5, 2)), Some(&2));
    ink.undo();
    assert!(ink.colors.is_empty());
}
