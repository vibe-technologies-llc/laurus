use glam::{DVec2, DVec3};

use crate::filling::Shape;

pub(crate) const LEVEL_WITHIN: f64 = 0.01;

pub(crate) type Side = [DVec2; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crossed {
    pub at: f64,
    pub steep: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Filled {
    pub least: f64,
    pub most: f64,
    pub steep: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Rows {
    pub begins: f64,
    pub across: f64,
    pub count: usize,
}

impl Rows {
    pub fn middle(&self, row: usize) -> f64 {
        self.begins + (row as f64 + 0.5) * self.across
    }

    pub fn row_of(&self, at: f64) -> usize {
        ((at - self.begins) / self.across)
            .floor()
            .clamp(0.0, self.count.saturating_sub(1) as f64) as usize
    }

    fn passed_by(&self, side: &Side) -> impl Iterator<Item = usize> + use<> {
        let [least, most] = [side[0].x.min(side[1].x), side[0].x.max(side[1].x)];
        let rows = *self;

        (self.row_of(least)..=self.row_of(most)).filter(move |row| {
            let at = rows.middle(*row);

            least <= at && at < most
        })
    }
}

pub(crate) fn cut_by_the_plane(triangles: &[[DVec3; 3]]) -> Vec<Side> {
    triangles
        .iter()
        .filter_map(|corners| {
            let mut crossed = [(0, 1), (1, 2), (2, 0)]
                .into_iter()
                .filter_map(|(one, other)| {
                    let (one, other) = (corners[one], corners[other]);

                    let (behind, before) = if one.z < 0.0 {
                        (one, other)
                    } else {
                        (other, one)
                    };

                    (behind.z < 0.0 && before.z >= 0.0).then(|| {
                        behind
                            .lerp(before, behind.z / (behind.z - before.z))
                            .truncate()
                    })
                });

            Some([crossed.next()?, crossed.next()?])
        })
        .collect()
}

fn crossed_by([from, to]: &Side, at: f64) -> Option<Crossed> {
    let steep = (to.y - from.y) / (to.x - from.x);
    let passes = from.x.min(to.x) <= at && at < from.x.max(to.x);

    passes.then(|| Crossed {
        at: from.y + (at - from.x) * steep,
        steep: steep.abs(),
    })
}

fn crossed_in(sides: &[Side], rows: &Rows) -> Vec<Vec<Crossed>> {
    let mut crossed = vec![Vec::new(); rows.count];

    for side in sides {
        for row in rows.passed_by(side) {
            crossed[row].extend(crossed_by(side, rows.middle(row)));
        }
    }

    for crossed in &mut crossed {
        crossed.sort_by(|one, other| one.at.total_cmp(&other.at));
    }

    crossed
}

fn between(crossed: &[Crossed]) -> Option<Filled> {
    let (least, most) = (crossed.first()?, crossed.last()?);

    Some(Filled {
        least: least.at,
        most: most.at,
        steep: most.steep,
    })
}

fn filled_in(sides: &[Side], rows: &Rows, is_one_piece: bool) -> Vec<Vec<Filled>> {
    crossed_in(sides, rows)
        .into_iter()
        .map(|crossed| {
            let is_closed = crossed.len().is_multiple_of(2);
            let part = if is_one_piece {
                crossed.len().max(1)
            } else if is_closed {
                2
            } else {
                1
            };

            crossed.chunks(part).filter_map(between).collect()
        })
        .collect()
}

fn filled_with(pieces: &[Vec<DVec2>], rows: &Rows) -> Vec<Vec<Filled>> {
    let mut filled = vec![Vec::new(); rows.count];

    for piece in pieces {
        let sides = || {
            piece
                .iter()
                .zip(piece.iter().cycle().skip(1))
                .map(|(from, to)| [*from, *to])
        };
        let across = piece.iter().fold(
            [DVec2::INFINITY, DVec2::NEG_INFINITY],
            |[least, most], corner| [least.min(*corner), most.max(*corner)],
        );

        for row in rows.passed_by(&across) {
            let mut crossed: Vec<Crossed> = sides()
                .filter_map(|side| crossed_by(&side, rows.middle(row)))
                .collect();

            crossed.sort_by(|one, other| one.at.total_cmp(&other.at));
            filled[row].extend(between(&crossed));
        }
    }

    filled
}

pub(crate) fn filled_by(shape: &Shape, sides: &[Side], rows: &Rows) -> Vec<Vec<Filled>> {
    if shape.filled_with.is_empty() {
        filled_in(sides, rows, shape.is_filled)
    } else {
        filled_with(&shape.filled_with, rows)
            .into_iter()
            .map(|filled| as_one(filled, LEVEL_WITHIN))
            .collect()
    }
}

pub(crate) fn as_one(mut filled: Vec<Filled>, within: f64) -> Vec<Filled> {
    filled.sort_by(|one, other| one.least.total_cmp(&other.least));

    let mut whole: Vec<Filled> = Vec::with_capacity(filled.len());

    for one in filled {
        match whole
            .last_mut()
            .filter(|last| one.least <= last.most + within)
        {
            Some(last) if one.most > last.most => {
                last.most = one.most;
                last.steep = one.steep;
            }

            Some(last) if one.most == last.most => last.steep = last.steep.min(one.steep),

            Some(_) => {}

            None => whole.push(one),
        }
    }

    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(least: f64, most: f64) -> Filled {
        Filled {
            least,
            most,
            steep: 0.0,
        }
    }

    #[test]
    fn a_ring_is_filled_between_its_sides_and_empty_in_its_middle() {
        let ring = |least: f64, most: f64| {
            let corners = [
                DVec2::new(least, least),
                DVec2::new(most, least),
                DVec2::new(most, most),
                DVec2::new(least, most),
            ];

            [0, 1, 2, 3].map(|at| [corners[at], corners[(at + 1) % 4]])
        };

        let sides = [ring(0.0, 4.0), ring(1.0, 3.0)].concat();
        let rows = Rows {
            begins: 0.0,
            across: 1.0,
            count: 4,
        };

        let hollow = filled_in(&sides, &rows, false);
        let whole = filled_in(&sides, &rows, true);

        assert_eq!(hollow[0], [filled(0.0, 4.0)]);
        assert_eq!(hollow[1], [filled(0.0, 1.0), filled(3.0, 4.0)]);
        assert_eq!(whole[1], [filled(0.0, 4.0)]);
    }

    #[test]
    fn a_shape_told_what_it_is_filled_with_is_filled_with_that_whatever_sides_it_shows() {
        let corners = |least: DVec2, most: DVec2| {
            vec![
                least,
                DVec2::new(most.x, least.y),
                most,
                DVec2::new(least.x, most.y),
            ]
        };
        let shape = Shape {
            filled_with: vec![
                corners(DVec2::ZERO, DVec2::new(2.0, 1.0)),
                vec![
                    DVec2::new(0.0, 1.0),
                    DVec2::new(2.0, 1.0),
                    DVec2::splat(2.0),
                ],
                corners(DVec2::new(1.0, 3.0), DVec2::new(2.0, 4.0)),
            ],
            ..Shape::default()
        };
        let rows = Rows {
            begins: 0.0,
            across: 1.0,
            count: 3,
        };
        let a_side_alone = [[DVec2::new(0.0, 0.5), DVec2::new(3.0, 0.5)]];

        let filled = filled_by(&shape, &a_side_alone, &rows);
        let sloped = |most: f64| Filled {
            steep: 0.5,
            ..self::filled(0.0, most)
        };

        assert_eq!(filled[0], [sloped(1.25)]);
        assert_eq!(filled[1], [sloped(1.75), self::filled(3.0, 4.0)]);
        assert!(filled[2].is_empty());
    }

    #[test]
    fn what_touches_is_one_and_what_stands_apart_is_not() {
        let apart = vec![filled(2.0, 3.0), filled(0.0, 1.0), filled(1.005, 1.5)];

        assert_eq!(as_one(apart, 0.01), [filled(0.0, 1.5), filled(2.0, 3.0)]);
    }

    #[test]
    fn a_triangle_beside_the_plane_or_flat_against_it_is_not_cut() {
        let at = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
        let through = [at(0.0, 0.0, -1.0), at(2.0, 0.0, -1.0), at(0.0, 2.0, 1.0)];
        let beside = through.map(|corner| corner + DVec3::Z * 3.0);
        let against = through.map(|corner| corner.with_z(0.0));

        assert_eq!(
            cut_by_the_plane(&[through, beside, against]),
            [[DVec2::new(1.0, 1.0), DVec2::new(0.0, 1.0)]]
        );
    }
}
