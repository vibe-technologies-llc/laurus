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

#[cfg(test)]
mod tests {
    use super::{CURVES, Curve};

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
}
