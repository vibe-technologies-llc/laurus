use std::{f32::consts::TAU, time::Duration};

use glam::Vec2;

const LEAST_FOCUS: f32 = 0.05;
const LEAST_BLADES: u32 = 3;
const PLASTIC: [f64; 2] = [0.754_877_666_246_693, 0.569_840_290_998_053];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub radius: f32,
    pub focused_at: f32,
    pub blades: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shutter {
    pub seconds: f32,
    pub turning: f32,
}

impl Default for Lens {
    fn default() -> Self {
        Self::NONE
    }
}

impl Default for Shutter {
    fn default() -> Self {
        Self::NONE
    }
}

impl Lens {
    pub const NONE: Self = Self {
        radius: 0.0,
        focused_at: f32::INFINITY,
        blades: 0,
    };

    pub fn of(f_number: f32, sensor: f32, vertical_field: f32, focused_at: f32) -> Self {
        let long = sensor * 0.5 / (vertical_field * 0.5).tan();

        Self {
            radius: long / f_number * 0.5,
            focused_at,
            blades: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.radius > 0.0 && self.radius.is_finite() && !self.focused_at.is_nan()
    }

    pub fn per_metre_in_focus(&self) -> f32 {
        self.focused_at.max(LEAST_FOCUS).recip()
    }

    #[must_use]
    pub fn between(self, to: Self, share: f32) -> Self {
        match (self.is_open(), to.is_open()) {
            (false, false) => Self::NONE,

            (true, false) => Self {
                radius: self.radius * (1.0 - share),
                ..self
            },

            (false, true) => Self {
                radius: to.radius * share,
                ..to
            },

            (true, true) => {
                let mixed = |from: f32, to: f32| from + (to - from) * share;

                Self {
                    radius: mixed(self.radius, to.radius),
                    focused_at: mixed(self.per_metre_in_focus(), to.per_metre_in_focus()).recip(),
                    blades: if share < 0.5 { self.blades } else { to.blades },
                }
            }
        }
    }

    pub(crate) fn point(&self, number: u32) -> Vec2 {
        let [one, other] = PLASTIC.map(|step| (step * f64::from(number) + 0.5).fract() as f32);

        self.radius * within_the_rim(self.blades, one, other)
    }
}

fn within_the_rim(blades: u32, one: f32, other: f32) -> Vec2 {
    let toward = |turned: f32| Vec2::new(turned.sin(), -turned.cos());

    if blades < LEAST_BLADES {
        return toward(one * TAU) * other.sqrt();
    }

    let which = one * blades as f32;
    let [from, to] =
        [which.floor(), which.floor() + 1.0].map(|corner| toward(corner / blades as f32 * TAU));

    from.lerp(to, which.fract()) * other.sqrt()
}

impl Shutter {
    pub const NONE: Self = Self {
        seconds: 0.0,
        turning: 0.0,
    };

    pub fn is_open(&self) -> bool {
        self.seconds > 0.0 && self.seconds.is_finite()
    }

    #[must_use]
    pub fn between(self, to: Self, share: f32) -> Self {
        let mixed = |from: f32, to: f32| from + (to - from) * share;

        Self {
            seconds: mixed(self.seconds, to.seconds),
            turning: match (self.is_open(), to.is_open()) {
                (true, false) => self.turning,
                (false, true) => to.turning,
                _ => mixed(self.turning, to.turning),
            },
        }
    }

    pub(crate) fn frames_open(&self, since_the_last: Duration) -> f32 {
        if since_the_last.is_zero() {
            0.0
        } else {
            self.seconds / since_the_last.as_secs_f32()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Lens, Shutter};

    const FIFTY: f32 = 0.471_1;

    fn opened(f_number: f32, focused_at: f32) -> Lens {
        Lens::of(f_number, 0.024, FIFTY, focused_at)
    }

    #[test]
    fn a_lens_is_as_wide_as_its_length_over_the_f_number() {
        let lens = opened(2.0, 3.0);

        assert!((lens.radius - 0.0125).abs() < 1e-4, "{lens:?}");
        assert!((opened(4.0, 3.0).radius * 2.0 - lens.radius).abs() < 1e-6);
        assert!((Lens::of(2.0, 0.012, FIFTY, 3.0).radius * 2.0 - lens.radius).abs() < 1e-6);
    }

    #[test]
    fn a_lens_is_eased_open_where_it_will_focus_and_pulled_by_dioptres() {
        let [near, far] = [opened(2.0, 1.0), opened(4.0, 4.0)];

        let opening = Lens::NONE.between(near, 0.5);
        let pulled = near.between(far, 0.5);

        assert_eq!(opening.focused_at.to_bits(), near.focused_at.to_bits());
        assert!((opening.radius * 2.0 - near.radius).abs() < 1e-7);
        assert!((pulled.focused_at - 1.6).abs() < 1e-5);
        assert!(!near.between(Lens::NONE, 1.0).is_open());
        assert_eq!(Lens::NONE.between(Lens::NONE, 0.3), Lens::NONE);
    }

    #[test]
    fn points_of_a_lens_fill_it_evenly_and_never_leave_it() {
        for blades in [0, 3, 5, 8] {
            let lens = Lens {
                blades,
                ..opened(2.0, 3.0)
            };
            let points: Vec<_> = (0..4096).map(|number| lens.point(number)).collect();

            let mean = points.iter().sum::<glam::Vec2>() / points.len() as f32;
            let farthest = points
                .iter()
                .map(|point| point.length())
                .fold(0.0, f32::max);

            assert!(mean.length() < lens.radius * 0.01, "{blades}: {mean}");
            assert!(farthest <= lens.radius * 1.000_01);
            assert!(farthest > lens.radius * 0.95);
        }
    }

    #[test]
    fn a_shutter_is_open_for_as_long_at_any_frame_rate() {
        let shutter = Shutter {
            seconds: 0.02,
            turning: 0.0,
        };

        for frames in [30_u32, 60, 144] {
            let open = shutter.frames_open(Duration::from_secs(1) / frames);

            assert!((open / frames as f32 - shutter.seconds).abs() < 1e-6);
        }

        assert_eq!(shutter.frames_open(Duration::ZERO).to_bits(), 0);
        assert!(shutter.frames_open(Duration::MAX) < 1e-9);
    }

    #[test]
    fn a_shutter_opens_by_degrees_heeding_as_much_of_a_turn_as_the_one_that_is_open() {
        let of_a_shot = Shutter {
            seconds: 0.04,
            turning: 1.0,
        };
        let of_an_eye = Shutter {
            seconds: 0.02,
            turning: 0.0,
        };

        let opening = Shutter::NONE.between(of_a_shot, 0.25);
        let handed_on = of_an_eye.between(of_a_shot, 0.5);

        assert!((opening.seconds - 0.01).abs() < 1e-6);
        assert!((opening.turning - 1.0).abs() < 1e-6);
        assert!((handed_on.seconds - 0.03).abs() < 1e-6);
        assert!((handed_on.turning - 0.5).abs() < 1e-6);
        assert!(!of_a_shot.between(Shutter::NONE, 1.0).is_open());
    }
}
