use glam::{DVec2, DVec3};

const LEAST_APART: f64 = 0.1;
const MOST_COLUMNS: f64 = 40_000.0;
const FEWEST_COLUMNS_A_SIDE: f64 = 4.0;
const MOST_HEIGHTS: usize = 1024;
const ONE_HEIGHT_WITHIN: f64 = 1e-6;
const ONE_FACE_WITHIN: f64 = 1e-3;
const LEAST_GAP_WATER_FINDS: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Filled {
    height: f64,
    cubic_metres: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    filled: Vec<Filled>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    from: f64,
    to: f64,
}

#[derive(Clone, Copy)]
struct Crossed {
    height: f64,
    looks_up: bool,
}

pub(crate) struct Columns {
    half: DVec2,
    high: f64,
    apart: DVec2,
    across: usize,
    along: usize,
    solid: Vec<Vec<Span>>,
    crossed: Vec<Vec<Crossed>>,
    touched: Vec<usize>,
}

fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|one, other| one.from.total_cmp(&other.from));

    let mut joined: Vec<Span> = Vec::with_capacity(spans.len());

    for span in spans {
        match joined.last_mut() {
            Some(last) if span.from <= last.to => last.to = last.to.max(span.to),
            _ => joined.push(span),
        }
    }

    joined
}

fn solid_between(crossed: &mut [Crossed]) -> Vec<Span> {
    crossed.sort_by(|one, other| {
        one.height
            .total_cmp(&other.height)
            .then(one.looks_up.cmp(&other.looks_up))
    });

    for at in 1..crossed.len() {
        let [under, over] = [crossed[at - 1], crossed[at]];

        if under.looks_up && !over.looks_up && over.height - under.height < ONE_FACE_WITHIN {
            crossed.swap(at - 1, at);
        }
    }

    (0..=crossed.len())
        .filter_map(|at| {
            let under = at.checked_sub(1).and_then(|under| crossed.get(under));
            let over = crossed.get(at);

            let is_solid = over.is_some_and(|over| over.looks_up)
                || under.is_some_and(|under| !under.looks_up);

            is_solid.then_some(Span {
                from: under.map_or(f64::NEG_INFINITY, |under| under.height),
                to: over.map_or(f64::INFINITY, |over| over.height),
            })
        })
        .collect()
}

impl Span {
    fn is_beside(&self, other: &Self) -> bool {
        self.to.min(other.to) - self.from.max(other.from) > LEAST_GAP_WATER_FINDS
    }

    fn away_from(&self, height: f64) -> f64 {
        (self.from - height).max(height - self.to).max(0.0)
    }
}

impl Measure {
    pub fn of_a_box(size: DVec3) -> Self {
        Self {
            filled: vec![
                Filled {
                    height: 0.0,
                    cubic_metres: 0.0,
                },
                Filled {
                    height: size.y,
                    cubic_metres: size.element_product(),
                },
            ],
        }
    }

    fn of_what_is_free(free: impl Iterator<Item = Span>, square_metres: f64) -> Option<Self> {
        let mut changes: Vec<(f64, f64)> = free
            .flat_map(|span| [(span.from, square_metres), (span.to, -square_metres)])
            .collect();

        changes.sort_by(|(one, _), (other, _)| one.total_cmp(other));

        let mut filled: Vec<Filled> = Vec::new();
        let mut open = 0.0;

        for (height, more) in changes {
            match filled.last().copied() {
                Some(last) if height - last.height > ONE_HEIGHT_WITHIN => filled.push(Filled {
                    height,
                    cubic_metres: last.cubic_metres + open * (height - last.height),
                }),

                Some(_) => {}

                None => filled.push(Filled {
                    height,
                    cubic_metres: 0.0,
                }),
            }

            open += more;
        }

        let measure = Self { filled };

        (measure.holds() > 0.0).then(|| measure.told_shortly())
    }

    fn told_shortly(self) -> Self {
        let (Some(first), Some(last)) = (self.filled.first(), self.filled.last()) else {
            return self;
        };

        if self.filled.len() <= MOST_HEIGHTS {
            return self;
        }

        let apart = (last.height - first.height) / (MOST_HEIGHTS - 1) as f64;

        let filled = (0..MOST_HEIGHTS)
            .map(|number| {
                let height = first.height + apart * number as f64;

                Filled {
                    height,
                    cubic_metres: self.holds_below(height),
                }
            })
            .collect();

        Self { filled }
    }

    pub fn holds(&self) -> f64 {
        self.filled.last().map_or(0.0, |last| last.cubic_metres)
    }

    pub fn floor(&self) -> f64 {
        self.stands_at(0.0)
    }

    pub fn holds_below(&self, height: f64) -> f64 {
        let next = self.filled.partition_point(|at| at.height < height);
        let Some(under) = next.checked_sub(1).map(|under| self.filled[under]) else {
            return 0.0;
        };
        let Some(over) = self.filled.get(next) else {
            return under.cubic_metres;
        };

        let share = (height - under.height) / (over.height - under.height);

        under.cubic_metres + (over.cubic_metres - under.cubic_metres) * share
    }

    pub fn stands_at(&self, cubic_metres: f64) -> f64 {
        if cubic_metres <= 0.0 {
            let next = self.filled.partition_point(|at| at.cubic_metres <= 0.0);

            return self.filled[next.saturating_sub(1)].height;
        }

        let next = self
            .filled
            .partition_point(|at| at.cubic_metres < cubic_metres);
        let under = self.filled[next.saturating_sub(1)];
        let Some(over) = self.filled.get(next) else {
            return under.height;
        };

        let share = (cubic_metres - under.cubic_metres) / (over.cubic_metres - under.cubic_metres);

        under.height + (over.height - under.height) * share
    }
}

impl Columns {
    pub fn over(size: DVec3) -> Option<Self> {
        if !(size.is_finite() && size.min_element() > 0.0) {
            return None;
        }

        let sides = DVec2::new(size.x, size.z);
        let apart = LEAST_APART.max((sides.element_product() / MOST_COLUMNS).sqrt());

        let count = (sides / apart).round().clamp(
            DVec2::splat(FEWEST_COLUMNS_A_SIDE),
            DVec2::splat(MOST_COLUMNS),
        );
        let [across, along] = count.to_array().map(|count| count as usize);

        Some(Self {
            half: sides * 0.5,
            high: size.y,
            apart: sides / count,
            across,
            along,
            solid: vec![Vec::new(); across * along],
            crossed: vec![Vec::new(); across * along],
            touched: Vec::new(),
        })
    }

    fn middle_of(&self, over: usize, down: usize) -> DVec2 {
        (DVec2::new(over as f64, down as f64) + 0.5) * self.apart - self.half
    }

    fn between(least: f64, most: f64, half: f64, apart: f64, count: usize) -> [usize; 2] {
        [
            ((least + half) / apart - 0.5).ceil().max(0.0) as usize,
            (((most + half) / apart - 0.5).floor() + 1.0).clamp(0.0, count as f64) as usize,
        ]
    }

    pub fn meets(&mut self, corners: [DVec3; 3], is_ground: bool) {
        let [a, b, c] = corners;

        let normal = (b - a).cross(c - a);

        if !normal.is_finite() || normal.y.abs() <= f64::EPSILON * normal.length() {
            return;
        }

        let [least, most] = [a.min(b).min(c), a.max(b).max(c)];

        let [left, right] = Self::between(least.x, most.x, self.half.x, self.apart.x, self.across);
        let [near, far] = Self::between(least.z, most.z, self.half.y, self.apart.y, self.along);

        let way = normal.y.signum();
        let is_within = |at: DVec2| {
            [(a, b), (b, c), (c, a)].into_iter().all(|(one, other)| {
                let is_told_first = (one.x, one.z) < (other.x, other.z);
                let (from, to, turned) = if is_told_first {
                    (one, other, way)
                } else {
                    (other, one, -way)
                };

                let side = DVec2::new(to.x - from.x, to.z - from.z)
                    .perp_dot(at - DVec2::new(from.x, from.z))
                    * turned;

                side < 0.0 || (side == 0.0 && is_told_first == (way > 0.0))
            })
        };

        for down in near..far {
            for over in left..right {
                let at = self.middle_of(over, down);

                if !is_within(at) {
                    continue;
                }

                let height = a.y - (normal.x * (at.x - a.x) + normal.z * (at.y - a.z)) / normal.y;

                if is_ground && height > self.high {
                    continue;
                }

                let place = down * self.across + over;

                if self.crossed[place].is_empty() {
                    self.touched.push(place);
                }

                self.crossed[place].push(Crossed {
                    height,
                    looks_up: is_ground || normal.y > 0.0,
                });
            }
        }
    }

    pub fn has_met_one_whole(&mut self) {
        for place in self.touched.drain(..) {
            let mut crossed = std::mem::take(&mut self.crossed[place]);

            self.solid[place].extend(solid_between(&mut crossed));
        }
    }

    fn free(&mut self) -> Vec<Vec<Span>> {
        let high = self.high;

        self.solid
            .iter_mut()
            .map(|solid| {
                let mut free = Vec::new();
                let mut from = 0.0;

                for solid in joined(std::mem::take(solid)) {
                    if solid.from > from {
                        free.push(Span {
                            from,
                            to: solid.from.min(high),
                        });
                    }

                    from = solid.to.max(from);

                    if from >= high {
                        break;
                    }
                }

                if from < high {
                    free.push(Span { from, to: high });
                }

                free
            })
            .collect()
    }

    fn beside(&self, place: usize) -> impl Iterator<Item = usize> + use<> {
        let (across, along) = (self.across, self.along);
        let (over, down) = (place % across, place / across);

        [
            (over > 0).then(|| place - 1),
            (over + 1 < across).then_some(place + 1),
            (down > 0).then(|| place - across),
            (down + 1 < along).then_some(place + across),
        ]
        .into_iter()
        .flatten()
    }

    fn nearest_the_middle(&self, free: &[Vec<Span>]) -> Option<(usize, usize)> {
        free.iter()
            .enumerate()
            .flat_map(|(place, spans)| {
                let aside = self
                    .middle_of(place % self.across, place / self.across)
                    .length_squared();

                spans.iter().enumerate().map(move |(nth, span)| {
                    let away = span.away_from(self.high * 0.5);

                    (away * away + aside, (place, nth))
                })
            })
            .min_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, found)| found)
    }

    pub fn measured(mut self) -> Option<Measure> {
        let free = self.free();
        let first = self.nearest_the_middle(&free)?;

        let mut is_reached: Vec<Vec<bool>> =
            free.iter().map(|spans| vec![false; spans.len()]).collect();
        let mut reached = vec![first];
        let mut looked_at = 0;

        is_reached[first.0][first.1] = true;

        while let Some((place, nth)) = reached.get(looked_at).copied() {
            looked_at += 1;

            for beside in self.beside(place) {
                for (other, span) in free[beside].iter().enumerate() {
                    if !is_reached[beside][other] && span.is_beside(&free[place][nth]) {
                        is_reached[beside][other] = true;
                        reached.push((beside, other));
                    }
                }
            }
        }

        Measure::of_what_is_free(
            reached.into_iter().map(|(place, nth)| free[place][nth]),
            self.apart.element_product(),
        )
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{Columns, Measure};

    const ROOM: DVec3 = DVec3::new(4.0, 3.0, 6.0);

    fn a_box(at: DVec3, half: DVec3) -> Vec<[DVec3; 3]> {
        let corner = |x: f64, y: f64, z: f64| at + half * DVec3::new(x, y, z);

        [
            (DVec3::X, DVec3::Y, DVec3::Z),
            (DVec3::Y, DVec3::Z, DVec3::X),
            (DVec3::Z, DVec3::X, DVec3::Y),
        ]
        .into_iter()
        .flat_map(|(out, one, other)| {
            [1.0, -1.0].into_iter().flat_map(move |way| {
                let at = |a: f64, b: f64| {
                    let to = out * way + one * a * way + other * b;

                    corner(to.x, to.y, to.z)
                };

                [
                    [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0)],
                    [at(-1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
                ]
            })
        })
        .collect()
    }

    fn a_room_with(solids: &[(DVec3, DVec3)]) -> Measure {
        let mut columns = Columns::over(ROOM).expect("a room");

        for (at, half) in solids {
            for corners in a_box(*at, *half) {
                columns.meets(corners, false);
            }

            columns.has_met_one_whole();
        }

        columns.measured().expect("something is free")
    }

    #[test]
    fn a_room_with_nothing_in_it_holds_its_box() {
        for measure in [a_room_with(&[]), Measure::of_a_box(ROOM)] {
            assert!((measure.holds() - 72.0).abs() < 1e-9, "{measure:?}");
            assert!((measure.stands_at(24.0) - 1.0).abs() < 1e-9, "{measure:?}");
            assert!((measure.holds_below(2.5) - 60.0).abs() < 1e-9);
            assert!(measure.floor().abs() < 1e-9);
        }
    }

    #[test]
    fn a_floor_a_step_and_a_pillar_take_their_room_from_the_water() {
        let floor = (DVec3::new(0.0, 0.0, 0.0), DVec3::new(5.0, 0.25, 5.0));
        let step = (DVec3::new(-1.0, 0.5, 0.0), DVec3::new(1.0, 0.5, 5.0));
        let pillar = (DVec3::new(1.0, 1.5, 1.0), DVec3::new(0.5, 5.0, 0.5));

        let measure = a_room_with(&[floor, step, pillar]);

        let lower = 2.0 * 6.0 - 1.0;

        assert!((measure.floor() - 0.25).abs() < 1e-9, "{measure:?}");
        assert!((measure.holds_below(1.0) - lower * 0.75).abs() < 1e-6);
        assert!((measure.holds_below(2.0) - lower * 1.75 - 12.0).abs() < 1e-6);
        assert!((measure.stands_at(lower * 0.75 + 23.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn what_lies_under_a_floor_or_behind_a_wall_is_no_part_of_the_room() {
        let floor = (DVec3::new(0.0, 1.0, 0.0), DVec3::new(5.0, 0.1, 5.0));
        let wall = (DVec3::new(0.0, 1.5, 2.0), DVec3::new(5.0, 5.0, 0.1));

        let measure = a_room_with(&[floor, wall]);

        assert!((measure.floor() - 1.1).abs() < 1e-9, "{measure:?}");
        assert!(
            (measure.holds() - 4.0 * 4.9 * 1.9).abs() < 1e-6,
            "{measure:?}"
        );
    }

    #[test]
    fn ground_that_goes_over_a_room_is_its_roof_and_ground_within_it_its_floor() {
        let slope = |lift: f64| {
            let at = |x: f64, z: f64| DVec3::new(x, lift + x * 0.25, z);

            [
                [at(-9.0, -9.0), at(-9.0, 9.0), at(9.0, -9.0)],
                [at(9.0, -9.0), at(-9.0, 9.0), at(9.0, 9.0)],
            ]
        };
        let under = |lift: f64| {
            let mut columns = Columns::over(ROOM).expect("a room");

            for corners in slope(lift) {
                columns.meets(corners, true);
            }

            columns.has_met_one_whole();
            columns.measured().expect("something is free").holds()
        };

        assert!((under(20.0) - 72.0).abs() < 1e-6, "{}", under(20.0));
        assert!((under(1.0) - 48.0).abs() < 1e-6, "{}", under(1.0));
    }

    #[test]
    fn a_measure_of_many_heights_is_told_shortly_and_says_nearly_the_same() {
        let mut columns = Columns::over(DVec3::new(20.0, 3.0, 20.0)).expect("a room");

        let bowl = |x: f64, z: f64| DVec3::new(x, (x * x + z * z) * 0.01, z);

        for across in -20..20 {
            for along in -20..20 {
                let [x, z] = [f64::from(across) * 0.5, f64::from(along) * 0.5];

                for corners in [
                    [bowl(x, z), bowl(x, z + 0.5), bowl(x + 0.5, z)],
                    [bowl(x + 0.5, z), bowl(x, z + 0.5), bowl(x + 0.5, z + 0.5)],
                ] {
                    columns.meets(corners, true);
                }
            }
        }

        columns.has_met_one_whole();

        let measure = columns.measured().expect("a bowl");

        assert!(measure.filled.len() <= super::MOST_HEIGHTS);

        for height in [0.2, 0.5, 0.9] {
            let holds = std::f64::consts::PI * height * height / 0.02;

            assert!(
                (measure.holds_below(height) / holds - 1.0).abs() < 0.02,
                "{height}: {} against {holds}",
                measure.holds_below(height),
            );
            assert!((measure.stands_at(measure.holds_below(height)) - height).abs() < 1e-9);
        }
    }
}
