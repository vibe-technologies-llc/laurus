pub const EASED_OUT: &str = "out";
pub const EASED_IN_AND_OUT: &str = "in-out";
pub const CURVES: [&str; 4] = ["linear", "in", EASED_OUT, EASED_IN_AND_OUT];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    #[default]
    Linear,
    In,
    Out,
    InOut,
}

impl Curve {
    pub const ALL: [Self; 4] = [Self::Linear, Self::In, Self::Out, Self::InOut];

    pub fn named(name: &str) -> Option<Self> {
        let index = CURVES.iter().position(|known| *known == name)?;

        Some(Self::ALL[index])
    }

    pub const fn name(self) -> &'static str {
        CURVES[self as usize]
    }

    pub fn at(self, share: f64) -> f64 {
        let share = if share > 0.0 { share.min(1.0) } else { 0.0 };

        match self {
            Self::Linear => share,
            Self::In => share.powi(3),
            Self::Out => 1.0 - (1.0 - share).powi(3),
            Self::InOut if share < 0.5 => 4.0 * share.powi(3),
            Self::InOut => 1.0 - (2.0 - 2.0 * share).powi(3) / 2.0,
        }
    }
}

pub const FARTHEST_SWING: f64 = 10.0;

const THOUSANDTHS: f64 = 1000.0;
const HALVINGS_TO_SOLVE: usize = 60;
const NO_CHANGE: f64 = 1e-9;
const LIKE_A_STRAIGHT_LINE: [f64; 4] = [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0];
const LIKE_EASED_IN: [f64; 4] = [1.0 / 3.0, 0.0, 2.0 / 3.0, 0.0];
const LIKE_EASED_OUT: [f64; 4] = [1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0];
const NEAREST_EASED_IN_AND_OUT: [f64; 4] = [0.66, 0.0, 0.34, 1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bend([i16; 4]);

const fn is_a_time(handle: usize) -> bool {
    handle % 2 == 0
}

const fn range_of(handle: usize) -> [f64; 2] {
    if is_a_time(handle) {
        [0.0, 1.0]
    } else {
        [-FARTHEST_SWING, FARTHEST_SWING]
    }
}

fn thousandths_of(handle: f64) -> i16 {
    (handle * THOUSANDTHS).round() as i16
}

fn along(t: f64, first: f64, second: f64) -> f64 {
    let left = 1.0 - t;

    3.0 * left * left * t * first + 3.0 * left * t * t * second + t * t * t
}

fn solved_for(share: f64, [x1, _, x2, _]: [f64; 4]) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);

    for _ in 0..HALVINGS_TO_SOLVE {
        let middle = 0.5 * (low + high);

        if along(middle, x1, x2) < share {
            low = middle;
        } else {
            high = middle;
        }
    }

    0.5 * (low + high)
}

pub fn share_of_a_bend(handles: [f64; 4], share: f64) -> f64 {
    if share >= 1.0 {
        1.0
    } else if share > 0.0 {
        along(solved_for(share, handles), handles[1], handles[3])
    } else {
        0.0
    }
}

pub fn halves_of_a_bend(handles: [f64; 4], share: f64) -> Option<[[f64; 4]; 2]> {
    if !(share > 0.0 && share < 1.0) {
        return None;
    }

    let [x1, y1, x2, y2] = handles;
    let t = solved_for(share, handles);
    let between =
        |from: [f64; 2], to: [f64; 2]| [0, 1].map(|axis| from[axis] + (to[axis] - from[axis]) * t);

    let first = between([0.0; 2], [x1, y1]);
    let middle = between([x1, y1], [x2, y2]);
    let last = between([x2, y2], [1.0; 2]);

    let before = between(first, middle);
    let after = between(middle, last);

    let at = between(before, after);

    if !(at[0] > 0.0 && at[0] < 1.0) {
        return None;
    }

    let within = |point: [f64; 2], from: [f64; 2], to: [f64; 2], straight: f64| {
        let wide = to[1] - from[1];
        let x = (point[0] - from[0]) / (to[0] - from[0]);
        let y = if wide.abs() < NO_CHANGE {
            straight
        } else {
            (point[1] - from[1]) / wide
        };

        [x, y]
    };
    let [ax, ay] = within(first, [0.0; 2], at, LIKE_A_STRAIGHT_LINE[1]);
    let [bx, by] = within(before, [0.0; 2], at, LIKE_A_STRAIGHT_LINE[3]);
    let [cx, cy] = within(after, at, [1.0; 2], LIKE_A_STRAIGHT_LINE[1]);
    let [dx, dy] = within(last, at, [1.0; 2], LIKE_A_STRAIGHT_LINE[3]);

    Some([[ax, ay, bx, by], [cx, cy, dx, dy]])
}

impl Bend {
    pub fn new(handles: [f64; 4]) -> Option<Self> {
        let is_within = handles.iter().enumerate().all(|(handle, said)| {
            let [least, most] = range_of(handle);

            (least..=most).contains(said)
        });

        is_within.then(|| Self(handles.map(thousandths_of)))
    }

    pub fn held(handles: [f64; 4]) -> Self {
        let mut held = LIKE_A_STRAIGHT_LINE;

        for (handle, (kept, said)) in held.iter_mut().zip(handles).enumerate() {
            let [least, most] = range_of(handle);

            if said.is_finite() {
                *kept = said.clamp(least, most);
            }
        }

        Self(held.map(thousandths_of))
    }

    pub fn nearest(curve: Curve) -> Self {
        Self::held(match curve {
            Curve::Linear => LIKE_A_STRAIGHT_LINE,
            Curve::In => LIKE_EASED_IN,
            Curve::Out => LIKE_EASED_OUT,
            Curve::InOut => NEAREST_EASED_IN_AND_OUT,
        })
    }

    pub fn handles(self) -> [f64; 4] {
        self.0.map(|handle| f64::from(handle) / THOUSANDTHS)
    }

    pub fn at(self, share: f64) -> f64 {
        share_of_a_bend(self.handles(), share)
    }

    pub fn halves(self, share: f64) -> Option<[Self; 2]> {
        halves_of_a_bend(self.handles(), share).map(|halves| halves.map(Self::held))
    }
}

#[cfg(test)]
mod tests {
    use super::{Bend, CURVES, Curve, FARTHEST_SWING, halves_of_a_bend, share_of_a_bend};

    const SHARES: usize = 1000;

    #[test]
    fn every_curve_begins_at_nothing_ends_whole_and_stays_between() {
        let curves: Vec<Curve> = CURVES
            .iter()
            .filter_map(|name| Curve::named(name))
            .collect();

        let halves = curves.iter().map(|curve| curve.at(0.5)).collect::<Vec<_>>();

        assert_eq!(curves, [Curve::Linear, Curve::In, Curve::Out, Curve::InOut]);
        assert_eq!(Curve::named("bounce"), None);
        assert_eq!(halves, [0.5, 0.125, 0.875, 0.5]);

        for curve in curves {
            let all: Vec<f64> = (0..=SHARES)
                .map(|step| curve.at(step as f64 / SHARES as f64))
                .collect();

            assert_eq!(curve.at(0.0), 0.0, "{curve:?}");
            assert_eq!(curve.at(1.0), 1.0, "{curve:?}");
            assert!(all.is_sorted(), "{curve:?}");
            assert!(all.iter().all(|at| (0.0..=1.0).contains(at)), "{curve:?}");

            for (beyond, held_to) in [(-1.0, 0.0), (2.0, 1.0), (f64::NAN, 0.0)] {
                assert_eq!(curve.at(beyond), held_to, "{curve:?} {beyond}");
            }
        }
    }

    #[test]
    fn a_bend_holds_to_the_published_values_of_the_eases_of_css() {
        let ease = Bend::new([0.25, 0.1, 0.25, 1.0]).expect("a bend");
        let in_and_out = Bend::new([0.42, 0.0, 0.58, 1.0]).expect("a bend");

        for (bend, share, published) in [
            (ease, 0.25, 0.408_511),
            (ease, 0.5, 0.802_403),
            (ease, 0.75, 0.960_459),
            (in_and_out, 0.25, 0.129_162),
            (in_and_out, 0.5, 0.5),
            (in_and_out, 0.75, 0.870_838),
        ] {
            assert!(
                (bend.at(share) - published).abs() < 1e-6,
                "{bend:?} {share}"
            );
        }
    }

    #[test]
    fn a_bend_is_whole_at_both_ends_goes_on_in_time_and_is_always_finite() {
        let swung = Bend::new([1.0, -FARTHEST_SWING, 0.0, FARTHEST_SWING]).expect("a bend");

        assert_eq!(swung.at(0.0), 0.0);
        assert_eq!(swung.at(1.0), 1.0);

        for (beyond, held_to) in [(-1.0, 0.0), (2.0, 1.0), (f64::NAN, 0.0)] {
            assert_eq!(swung.at(beyond), held_to, "{beyond}");
        }

        for step in 0..=SHARES {
            assert!(swung.at(step as f64 / SHARES as f64).is_finite());
        }

        let straight = Bend::nearest(Curve::Linear);
        let level = [1.0, 0.0, 0.0, 1.0];
        let times: Vec<f64> = (0..=SHARES)
            .map(|step| super::solved_for(step as f64 / SHARES as f64, level))
            .collect();

        assert!((straight.at(0.3) - 0.3).abs() < 1e-12);
        assert!(times.is_sorted());
    }

    #[test]
    fn a_bend_past_its_bounds_is_none_and_a_held_one_is_brought_within() {
        for said in [
            [-0.001, 0.0, 1.0, 1.0],
            [0.0, 10.001, 1.0, 1.0],
            [0.0, 0.0, 1.001, 1.0],
            [0.0, 0.0, 1.0, f64::NAN],
            [f64::INFINITY, 0.0, 1.0, 1.0],
        ] {
            assert_eq!(Bend::new(said), None, "{said:?}");
        }

        let held = Bend::held([2.0, -20.0, f64::NAN, 0.12345]);

        assert_eq!(held.handles(), [1.0, -10.0, 0.667, 0.123]);
    }

    #[test]
    fn the_nearest_bend_of_a_named_ease_stays_close_to_it() {
        for (curve, within) in [
            (Curve::Linear, 1e-9),
            (Curve::In, 2e-3),
            (Curve::Out, 2e-3),
            (Curve::InOut, 1e-2),
        ] {
            let bend = Bend::nearest(curve);

            for step in 0..=SHARES {
                let share = step as f64 / SHARES as f64;

                assert!(
                    (bend.at(share) - curve.at(share)).abs() < within,
                    "{curve:?} {share}"
                );
            }
        }
    }

    #[test]
    fn the_two_halves_of_a_bend_keep_its_curve() {
        for handles in [
            [0.25, 0.1, 0.25, 1.0],
            [0.4, -0.6, 0.6, 1.6],
            [0.0, 0.8, 1.0, 0.2],
        ] {
            for split in [0.1, 0.37, 0.5, 0.82] {
                let [first, second] = halves_of_a_bend(handles, split).expect("halves");
                let there = share_of_a_bend(handles, split);

                for step in 0..=SHARES {
                    let share = step as f64 / SHARES as f64;
                    let before = there * share_of_a_bend(first, share);
                    let after = there + (1.0 - there) * share_of_a_bend(second, share);

                    let was_before = share_of_a_bend(handles, share * split);
                    let was_after = share_of_a_bend(handles, split + share * (1.0 - split));

                    assert!(
                        (before - was_before).abs() < 1e-6,
                        "{handles:?} {split} {share}"
                    );
                    assert!(
                        (after - was_after).abs() < 1e-6,
                        "{handles:?} {split} {share}"
                    );
                }
            }
        }

        assert_eq!(halves_of_a_bend([0.0, 0.0, 1.0, 1.0], 0.0), None);
        assert_eq!(halves_of_a_bend([0.0, 0.0, 1.0, 1.0], 1.0), None);
    }
}
