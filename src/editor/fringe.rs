//! Fringe templates on actual bottom tips of the last tier.
use super::{Editor, Grid, HALF, Point};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Straight,
    Center,
    Edges,
    Alternate,
}

#[derive(Clone, Copy)]
pub struct Fringe {
    pub style: Style,
    pub short: u16,
    pub long: u16,
}
impl Default for Fringe {
    fn default() -> Self {
        Self {
            style: Style::Center,
            short: 2,
            long: 7,
        }
    }
}
pub struct Tail {
    pub anchor: Point,
    pub count: u16,
}
impl Editor {
    pub fn fringe_plan(&self, config: Fringe) -> Vec<Tail> {
        let Grid::Tiers(neck, tiers) = &self.grid else {
            return Vec::new();
        };
        let Some(last) = tiers.last() else {
            return Vec::new();
        };
        if self.previewing()
            || !(1..=100).contains(&config.long)
            || !(1..=config.long).contains(&config.short)
        {
            return Vec::new();
        }
        let width = last.width(*neck);
        let left = self.grid.neck_offset() - 2 * HALF * i32::from(last.pairs) + HALF;
        let bottom = self.grid.bounds().1;
        let radius = (width - 1) / 2;
        (0..width)
            .filter_map(|i| {
                let x = left + i * 2 * HALF;
                if self.strands().contains_key(&x) || !self.points.contains(&(x, bottom)) {
                    return None;
                }
                let edge = i.min(width - 1 - i);
                let count = match config.style {
                    Style::Straight => config.long,
                    Style::Alternate => {
                        if i % 2 == 0 {
                            config.long
                        } else {
                            config.short
                        }
                    }
                    _ if radius == 0 => config.long,
                    Style::Center | Style::Edges => {
                        let rank = if config.style == Style::Center {
                            edge
                        } else {
                            radius - edge
                        };
                        let extra =
                            (i32::from(config.long - config.short) * rank + radius / 2) / radius;
                        config.short + u16::try_from(extra).ok()?
                    }
                };
                Some(Tail {
                    anchor: (x, bottom),
                    count,
                })
            })
            .collect()
    }
    pub fn add_fringe(&mut self, config: Fringe, color: usize, tip: Option<usize>) -> bool {
        if self.palette().0.get(color).is_none()
            || tip.is_some_and(|i| self.palette().0.get(i).is_none())
        {
            return false;
        }
        let plan = self.fringe_plan(config);
        if plan.is_empty() {
            return false;
        }
        self.ink.finish();
        let mut strands = self.strands().clone();
        for Tail {
            anchor: (x, y),
            count,
        } in plan
        {
            strands.insert(x, count);
            for n in 1..=count {
                let p = (x, y + i32::from(n));
                self.points.insert(p);
                let bead = if n == count {
                    tip.unwrap_or(color)
                } else {
                    color
                };
                self.ink.paint(p, Some(bead));
            }
        }
        self.finish_strand(strands);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{Grid, HALF, Tier};
    fn sample(width: i32) -> Editor {
        let mut e = Editor::demo();
        e.draft = Grid::uniform(width, 1, 3);
        e.create();
        e
    }
    #[test]
    fn symmetric_lengths_even_odd_and_single() {
        let v = Fringe {
            style: Style::Center,
            short: 2,
            long: 8,
        };
        let lengths = |width, fringe: Fringe| {
            sample(width)
                .fringe_plan(fringe)
                .into_iter()
                .map(|t| t.count)
                .collect::<Vec<_>>()
        };
        assert_eq!(lengths(1, v), [8]);
        assert_eq!(lengths(2, v), [8, 8]);
        assert_eq!(lengths(5, v), [2, 5, 8, 5, 2]);
        assert_eq!(lengths(6, v), [2, 5, 8, 8, 5, 2]);
        assert_eq!(
            lengths(
                5,
                Fringe {
                    style: Style::Alternate,
                    ..v
                }
            ),
            [8, 2, 8, 2, 8]
        );
        assert_eq!(
            lengths(
                5,
                Fringe {
                    style: Style::Edges,
                    ..v
                }
            ),
            [8, 5, 2, 5, 8]
        );
        assert_eq!(
            lengths(
                3,
                Fringe {
                    style: Style::Straight,
                    ..v
                }
            ),
            [8, 8, 8]
        );
        assert!(lengths(5, Fringe { long: 101, ..v }).is_empty());
        assert!(lengths(5, Fringe { short: 0, ..v }).is_empty());
    }
    #[test]
    fn centered_narrow_tier_skips_existing_and_undo_restores_exact_state() {
        let mut e = sample(5);
        e.draft = Grid::Tiers(
            5,
            vec![
                Tier::new(5, 0),
                Tier {
                    pairs: -1,
                    ..Tier::new(5, 2)
                },
            ],
        );
        e.create();
        assert!(e.add_strand((5 * HALF, 11), 1, 6));
        let colors = e.colors().clone();
        let points = e.points().clone();
        let config = Fringe {
            style: Style::Center,
            short: 2,
            long: 4,
        };
        assert!(!e.add_fringe(config, 1, Some(24)));
        assert!(e.add_fringe(config, 1, Some(4)));
        assert_eq!(e.strands().len(), 3);
        for x in [3 * HALF, 7 * HALF] {
            assert_eq!(e.colors().get(&(x, 12)), Some(&1));
            assert_eq!(e.colors().get(&(x, 13)), Some(&4));
        }
        assert_eq!(e.colors().get(&(5 * HALF, 12)), Some(&6));
        assert!(!e.add_fringe(config, 1, None));
        e.undo();
        assert_eq!(e.points(), &points);
        assert_eq!(e.colors(), &colors);
        e.redo();
        assert_eq!(e.points().len(), points.len() + 4);
        e.draft = Grid::Free(3, 3);
        assert!(!e.add_fringe(config, 0, None));
        e.create();
        assert!(!e.add_fringe(config, 0, None));
    }
}
