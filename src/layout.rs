//! Drawing coordinates only. Curvature never changes the bead topology or material count.
use crate::pattern::{Grid, HALF, Point};

pub enum Layout {
    Flat {
        sx: f32,
        sy: f32,
        size: (f32, f32),
    },
    Fan {
        span: f32,
        angle: f32,
        inner: f32,
        outer: f32,
    },
}
impl Layout {
    #[cfg(test)]
    pub fn new(grid: &Grid, curved: bool) -> Self {
        Self::drawing(grid, curved, &grid.points())
    }
    pub fn drawing(grid: &Grid, curved: bool, points: &std::collections::BTreeSet<Point>) -> Self {
        let (width, base_height) = grid.bounds();
        let height = if matches!(grid, Grid::Tiers(..)) {
            points.iter().map(|p| p.1).max().unwrap_or(base_height)
        } else {
            base_height
        };
        let (sx, sy) = match grid {
            Grid::Free(..) => (1., 1.),
            Grid::Loom(..) => (1., 0.82),
            Grid::Tiers(..) => (3. / HALF as f32, 1.),
        };
        let size = (width as f32 * sx, height as f32 * sy);
        if curved
            && let Grid::Tiers(_, tiers) = grid
            && let (Some(first), Some(last)) = (tiers.first(), tiers.last())
        {
            // Limit the angle to avoid folding back over the center line on long necklaces.
            let flare = (last.size - 1) as f32 / (first.size - 1) as f32 - 1.;
            let angle = (size.0 * flare / size.1).clamp(0.75, 2.5);
            let inner = size.0 / angle;
            return Self::Fan {
                span: width as f32,
                angle,
                inner,
                outer: inner + size.1,
            };
        }
        Self::Flat { sx, sy, size }
    }
    pub fn size(&self) -> (f32, f32) {
        match *self {
            Self::Flat { size, .. } => size,
            Self::Fan {
                angle,
                inner,
                outer,
                ..
            } => (
                2. * outer * (angle / 2.).sin(),
                outer - inner * (angle / 2.).cos(),
            ),
        }
    }
    pub fn place(&self, (x, y): Point) -> (f32, f32) {
        match *self {
            Self::Flat { sx, sy, .. } => (x as f32 * sx, y as f32 * sy),
            Self::Fan {
                span, angle, inner, ..
            } => {
                let (sin, cos) = ((x as f32 / span - 0.5) * angle).sin_cos();
                let r = inner + y as f32;
                (
                    self.size().0 / 2. + r * sin,
                    r * cos - inner * (angle / 2.).cos(),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Tier;
    #[test]
    fn fan_flare_preserves_axis_and_fits_every_tier() {
        let grid = Grid::Tiers(9, vec![Tier::new(5, 0), Tier::new(7, 3), Tier::new(9, 0)]);
        let fan = Layout::new(&grid, true);
        let (w, h) = grid.bounds();
        let (width, height) = fan.size();
        let (xtop, _) = fan.place((w - HALF, 0));
        let (xbottom, _) = fan.place((w - HALF, h));
        assert!(xbottom > xtop);
        for (x, y) in grid.points() {
            let (a, b) = fan.place((x, y));
            let (c, d) = fan.place((w - x, y));
            assert!((a + c - width).abs() < 0.001 && (b - d).abs() < 0.001);
            assert!(a >= -0.001 && b >= -0.001 && a <= width + 0.001 && b <= height + 0.001);
        }
    }
    #[test]
    fn loom_and_flat_schemes_keep_their_positions() {
        assert_eq!(Layout::new(&Grid::Loom(8, 1), true).size(), (7., 0.));
        assert_eq!(
            Layout::new(&Grid::uniform(3, 2, 4), false).place((HALF, 4)),
            (3., 4.)
        );
    }
}
