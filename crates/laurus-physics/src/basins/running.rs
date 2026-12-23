use bevy_ecs::entity::Entity;
use glam::DVec3;

use super::{
    measure::Measure,
    mouth::{Mouth, Strip},
};

const SHARE_OF_AN_OPENING_THAT_RUNS: f64 = 0.61;
const LEVELS_ARE_ONE_WITHIN: f64 = 1e-6;
const THINNEST_THAT_RUNS: f64 = 5e-4;
const HALVINGS: usize = 48;
const LIES_LEVEL_WITHIN: f64 = 1e-6;

#[derive(Clone, Debug)]
pub(crate) struct Held<'a> {
    pub measure: &'a Measure,
    pub bottom: f64,
    pub holds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum End {
    Room(usize),
    Endless { level: f64 },
    Outside,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ran {
    pub cubic_metres_a_second: f64,
    pub metres_a_second: f64,
    pub toward: DVec3,
    pub from: DVec3,
    pub wide: f64,
    pub lowest: f64,
    pub highest: f64,
    pub lands_at: Option<f64>,
    pub basins: [Option<Entity>; 2],
}

#[derive(Clone, Copy, Default)]
struct Rushes {
    cubic_metres_a_second: f64,
    square_metres: f64,
    aside: f64,
    lowest: f64,
    highest: f64,
}

struct Between<'a> {
    mouth: &'a Mouth,
    strips: &'a [Strip],
    gravity: f64,
}

impl Held<'_> {
    pub fn level(&self) -> f64 {
        self.bottom + self.measure.stands_at(self.holds)
    }

    fn level_with(&self, more: f64) -> f64 {
        self.bottom + self.measure.stands_at(self.holds + more)
    }

    fn above(&self, height: f64) -> f64 {
        (self.holds - self.measure.holds_below(height - self.bottom)).max(0.0)
    }

    fn has_room_for(&self) -> f64 {
        (self.measure.holds() - self.holds).max(0.0)
    }

    fn floor(&self) -> f64 {
        self.bottom + self.measure.floor()
    }
}

impl End {
    fn level(self, rooms: &[Held<'_>]) -> f64 {
        match self {
            Self::Room(room) => rooms[room].level(),
            Self::Endless { level } => level,
            Self::Outside => f64::NEG_INFINITY,
        }
    }
}

fn mean_of_the_roots(deep: f64, shallow: f64) -> f64 {
    let [one, other] = [deep, shallow].map(f64::sqrt);

    if one + other <= 0.0 {
        return 0.0;
    }

    2.0 / 3.0 * (deep + one * other + shallow) / (one + other)
}

impl Between<'_> {
    fn lies_level(&self) -> bool {
        self.mouth.up.y.abs() < LIES_LEVEL_WITHIN
    }

    fn sill(&self) -> f64 {
        self.strips
            .iter()
            .flat_map(|strip| [strip.from, strip.to])
            .map(|up| self.mouth.height_at(up))
            .fold(f64::INFINITY, f64::min)
    }

    fn rushes(&self, over: f64, under: f64) -> Rushes {
        let mut rushes = Rushes {
            lowest: f64::INFINITY,
            highest: f64::NEG_INFINITY,
            ..Rushes::default()
        };
        let mut weighed = 0.0;

        for strip in self.strips {
            let ends = [strip.from, strip.to].map(|up| self.mouth.height_at(up));
            let [low, high] = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            let long = strip.to - strip.from;

            let mut runs = |low: f64, high: f64, square_metres: f64, root: f64| {
                let runs = square_metres * root * (2.0 * self.gravity).sqrt();

                rushes.cubic_metres_a_second += runs;
                rushes.square_metres += square_metres;
                rushes.lowest = rushes.lowest.min(low);
                rushes.highest = rushes.highest.max(high);
                weighed += runs * strip.aside;
            };

            if high - low < LIES_LEVEL_WITHIN {
                if over > low {
                    runs(low, high, strip.wide * long, (over - under.max(low)).sqrt());
                }

                continue;
            }

            let a_metre_up = strip.wide * long / (high - low);
            let drowned = high.min(under);
            let [from, to] = [low.max(under), high.min(over)];

            if drowned > low {
                runs(
                    low,
                    drowned,
                    a_metre_up * (drowned - low),
                    (over - under).sqrt(),
                );
            }

            if to > from {
                runs(
                    from,
                    to,
                    a_metre_up * (to - from),
                    mean_of_the_roots(over - from, over - to),
                );
            }
        }

        if rushes.cubic_metres_a_second > 0.0 {
            rushes.aside = weighed / rushes.cubic_metres_a_second;
        }

        rushes
    }
}

fn levels_meet_after(upper: &Held<'_>, lower: &Held<'_>, wants: f64) -> f64 {
    let is_still_above = |gone: f64| upper.level_with(-gone) >= lower.level_with(gone);

    if is_still_above(wants) {
        return wants;
    }

    let [mut least, mut most] = [0.0, wants];

    for _ in 0..HALVINGS {
        let gone = (least + most) * 0.5;

        if is_still_above(gone) {
            least = gone;
        } else {
            most = gone;
        }
    }

    least
}

fn goes_through(
    between: &Between<'_>,
    rooms: &[Held<'_>],
    [(from, over), (to, under)]: [(End, f64); 2],
    seconds: f64,
) -> Option<(f64, Rushes)> {
    if over - under < LEVELS_ARE_ONE_WITHIN {
        return None;
    }

    let sill = between.sill();
    let drawn_down_to = sill.max(under);

    if over <= drawn_down_to {
        return None;
    }

    let rushes = between.rushes(over, under);
    let mut gone = rushes.cubic_metres_a_second * SHARE_OF_AN_OPENING_THAT_RUNS * seconds;

    if let End::Room(upper) = from {
        let upper = &rooms[upper];
        let is_a_film = !between.lies_level() && under < sill && over - sill < THINNEST_THAT_RUNS;

        if is_a_film {
            if sill > upper.floor() + LIES_LEVEL_WITHIN {
                return None;
            }

            gone = upper.holds;
        }

        gone = gone.min(upper.above(drawn_down_to));
    }

    if let End::Room(lower) = to {
        gone = gone.min(rooms[lower].has_room_for());
    }

    if let [End::Room(upper), End::Room(lower)] = [from, to] {
        gone = levels_meet_after(&rooms[upper], &rooms[lower], gone);
    }

    if let [End::Endless { level }, End::Room(lower)] = [from, to] {
        let lower = &rooms[lower];

        gone = gone.min(lower.measure.holds_below(level - lower.bottom) - lower.holds);
    }

    (gone > 0.0).then_some((gone, rushes))
}

pub(crate) fn runs_between(
    (mouth, strips): (&Mouth, &[Strip]),
    ends: [End; 2],
    rooms: &mut [Held<'_>],
    (gravity, seconds): (f64, f64),
) -> Option<Ran> {
    let between = Between {
        mouth,
        strips,
        gravity,
    };
    let levels = ends.map(|end| end.level(rooms));
    let runs_back = levels[1] > levels[0];
    let [upper, lower] = if runs_back { [1, 0] } else { [0, 1] };

    let (gone, rushes) = goes_through(
        &between,
        rooms,
        [upper, lower].map(|end| (ends[end], levels[end])),
        seconds,
    )?;

    if let End::Room(upper) = ends[upper] {
        rooms[upper].holds = (rooms[upper].holds - gone).max(0.0);
    }

    if let End::Room(lower) = ends[lower] {
        rooms[lower].holds += gone;
    }

    let cubic_metres_a_second = gone / seconds;
    let high = rushes.highest - rushes.lowest;
    let as_wide_as_high = rushes.square_metres.sqrt();

    Some(Ran {
        cubic_metres_a_second: if runs_back {
            -cubic_metres_a_second
        } else {
            cubic_metres_a_second
        },
        metres_a_second: cubic_metres_a_second
            / (rushes.square_metres * SHARE_OF_AN_OPENING_THAT_RUNS),
        toward: if runs_back { -mouth.ahead } else { mouth.ahead },
        from: (mouth.middle + mouth.right * rushes.aside)
            .with_y(f64::midpoint(rushes.highest, rushes.lowest)),
        wide: if high < LIES_LEVEL_WITHIN {
            as_wide_as_high
        } else {
            rushes.square_metres / high
        },
        lowest: rushes.lowest,
        highest: rushes.highest,
        lands_at: Some(levels[lower]).filter(|level| level.is_finite()),
        basins: [None; 2],
    })
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};

    use super::{End, Held, runs_between};
    use crate::basins::{
        measure::Measure,
        mouth::{Mouth, Strip},
    };

    const GRAVITY: f64 = 9.81;
    const STEP: f64 = 1.0 / 60.0;
    const SHARE: f64 = super::SHARE_OF_AN_OPENING_THAT_RUNS;

    fn a_mouth(height: f64, wide: f64, high: f64) -> (Mouth, Vec<Strip>) {
        let mouth = Mouth {
            middle: DVec3::new(0.0, height, 0.0),
            right: DVec3::X,
            up: DVec3::Y,
            ahead: DVec3::NEG_Z,
            half: DVec2::new(wide, high) * 0.5,
        };

        (mouth, mouth.strips(&[], 1.0))
    }

    fn a_hole_in_the_floor(wide: f64) -> (Mouth, Vec<Strip>) {
        let mouth = Mouth {
            middle: DVec3::ZERO,
            right: DVec3::X,
            up: DVec3::Z,
            ahead: DVec3::NEG_Y,
            half: DVec2::splat(wide * 0.5),
        };

        (mouth, mouth.strips(&[], 1.0))
    }

    fn held(measure: &Measure, bottom: f64, holds: f64) -> Held<'_> {
        Held {
            measure,
            bottom,
            holds,
        }
    }

    #[test]
    fn a_tank_runs_dry_through_its_floor_in_the_time_torricelli_gives() {
        for (side, deep, hole) in [(2.0, 1.0, 0.1), (5.0, 3.0, 0.5), (1.0, 0.4, 0.05)] {
            let measure = Measure::of_a_box(DVec3::new(side, deep, side));
            let (mouth, strips) = a_hole_in_the_floor(hole);
            let mut rooms = [held(&measure, 0.0, measure.holds())];
            let mut steps = 0;

            while rooms[0].holds > 0.0 && steps < 1_000_000 {
                runs_between(
                    (&mouth, &strips),
                    [End::Room(0), End::Outside],
                    &mut rooms,
                    (GRAVITY, STEP),
                );
                steps += 1;
            }

            let seconds = f64::from(steps) * STEP;
            let expected = side * side / (SHARE * hole * hole) * (2.0 * deep / GRAVITY).sqrt();

            assert!(
                (seconds / expected - 1.0).abs() < 0.03,
                "{seconds} s and not {expected}"
            );
        }
    }

    #[test]
    fn what_runs_is_as_much_as_the_laws_of_a_weir_an_orifice_and_a_drowned_one_say() {
        let measure = Measure::of_a_box(DVec3::splat(100.0));
        let root = (2.0 * GRAVITY).sqrt();
        let runs = |(mouth, strips): (Mouth, Vec<Strip>), over: f64, under: End| {
            runs_between(
                (&mouth, &strips),
                [End::Room(0), under],
                &mut [held(&measure, 0.0, over * 1e4)],
                (GRAVITY, STEP),
            )
            .map_or(0.0, |ran| ran.cubic_metres_a_second)
        };

        let weir = runs(a_mouth(2.0, 1.5, 2.0), 1.6, End::Outside);
        let orifice = runs(a_mouth(2.0, 0.1, 0.1), 7.0, End::Outside);
        let drowned = runs(a_mouth(2.0, 1.5, 2.0), 7.0, End::Endless { level: 6.0 });
        let partly = runs(a_mouth(2.0, 1.0, 2.0), 3.0, End::Endless { level: 2.0 });

        let by_a_weir = SHARE * 1.5 * 2.0 / 3.0 * root * 0.6_f64.powf(1.5);
        let by_an_orifice = SHARE * 0.01 * root * 5.0_f64.sqrt();
        let by_a_drowned_one = SHARE * 3.0 * root;
        let by_both = SHARE * root * (1.0 + 2.0 / 3.0);

        assert!((weir / by_a_weir - 1.0).abs() < 1e-6, "{weir}");
        assert!((orifice / by_an_orifice - 1.0).abs() < 1e-3, "{orifice}");
        assert!((drowned / by_a_drowned_one - 1.0).abs() < 1e-6, "{drowned}");
        assert!((partly / by_both - 1.0).abs() < 1e-6, "{partly}");
        assert_eq!(runs(a_mouth(2.0, 1.0, 2.0), 0.9, End::Outside), 0.0);
    }

    #[test]
    fn two_rooms_come_to_one_level_from_either_side_without_ever_passing_it() {
        let [wide, narrow] =
            [DVec3::new(8.0, 4.0, 5.0), DVec3::new(1.0, 5.0, 1.0)].map(Measure::of_a_box);

        for (mouth, first) in [
            (a_mouth(1.0, 1.0, 2.0), [120.0, 0.0]),
            (a_mouth(1.0, 3.0, 2.0), [40.0, 5.0]),
            (a_mouth(0.5, 0.2, 0.2), [160.0, 1.0]),
        ] {
            let mut rooms = [held(&wide, 0.0, first[0]), held(&narrow, 0.0, first[1])];
            let is_over = |rooms: &[Held<'_>; 2]| rooms[0].level() > rooms[1].level();

            let began_over = is_over(&rooms);

            for _ in 0..60 * 60 * 60 {
                runs_between(
                    (&mouth.0, &mouth.1),
                    [End::Room(0), End::Room(1)],
                    &mut rooms,
                    (GRAVITY, STEP),
                );

                let apart = rooms[0].level() - rooms[1].level();

                assert!(is_over(&rooms) == began_over || apart.abs() < 1e-9);
            }

            let holds = rooms[0].holds + rooms[1].holds;

            assert!((rooms[0].level() - rooms[1].level()).abs() < 1e-5);
            assert!((holds - first[0] - first[1]).abs() < 1e-9, "{holds}");
        }
    }

    #[test]
    fn a_room_filled_to_its_ceiling_takes_no_more_and_one_below_a_sea_fills_to_its_level() {
        let measure = Measure::of_a_box(DVec3::new(2.0, 2.0, 2.0));
        let (mouth, strips) = a_mouth(0.5, 0.5, 0.5);

        let filled_from = |level: f64| {
            let mut rooms = [held(&measure, 0.0, 0.0)];

            for _ in 0..6000 {
                runs_between(
                    (&mouth, &strips),
                    [End::Endless { level }, End::Room(0)],
                    &mut rooms,
                    (GRAVITY, STEP),
                );
            }

            rooms[0].holds
        };

        assert_eq!(filled_from(5.0), 8.0);
        assert!((filled_from(1.25) - 5.0).abs() < 1e-5);
        assert_eq!(filled_from(0.2), 0.0);
    }
}
