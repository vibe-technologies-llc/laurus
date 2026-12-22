use std::time::Duration;

use glam::DVec3;

const SECONDS_AHEAD: f64 = 3.0;
const SECONDS_IT_TAKES_TO_TURN: f64 = 0.25;
const FASTEST_ANYONE_GOES: f64 = 400.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Going {
    last: Option<DVec3>,
    each_second: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub from: DVec3,
    pub ahead: DVec3,
}

impl Going {
    pub fn is_at(&mut self, at: DVec3, passed: Duration) {
        let seconds = passed.as_secs_f64();

        if seconds <= 0.0 {
            return;
        }

        let went = self
            .last
            .replace(at)
            .map(|last| (at - last) / seconds)
            .filter(|went| went.length() <= FASTEST_ANYONE_GOES);

        self.each_second = went.map_or(DVec3::ZERO, |went| {
            let kept = (-seconds / SECONDS_IT_TAKES_TO_TURN).exp();

            went.lerp(self.each_second, kept)
        });
    }

    pub fn from(&self, from: DVec3) -> Way {
        Way {
            from,
            ahead: self.each_second * SECONDS_AHEAD,
        }
    }
}

impl Way {
    pub const fn standing(from: DVec3) -> Self {
        Self {
            from,
            ahead: DVec3::ZERO,
        }
    }

    pub fn passes(&self, stands: DVec3) -> f64 {
        let along = self.ahead.length_squared();

        if along <= f64::EPSILON {
            return self.from.distance(stands);
        }

        let share = ((stands - self.from).dot(self.ahead) / along).clamp(0.0, 1.0);

        (self.from + self.ahead * share).distance(stands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone_for_a_second(frames: u32) -> Going {
        let mut going = Going::default();

        for frame in 0..=frames {
            going.is_at(
                DVec3::X * 20.0 * f64::from(frame) / f64::from(frames),
                Duration::from_secs(1) / frames,
            );
        }

        going
    }

    #[test]
    fn the_way_one_goes_is_the_same_at_any_number_of_frames_a_second() {
        let [slow, fast] = [30, 240].map(gone_for_a_second);

        assert!((slow.each_second - DVec3::X * 20.0).length() < 0.5);
        assert!((slow.each_second - fast.each_second).length() < 0.2);
    }

    #[test]
    fn who_was_set_elsewhere_is_going_nowhere() {
        let mut going = gone_for_a_second(60);

        going.is_at(DVec3::Z * 9000.0, Duration::from_secs(1) / 60);

        assert_eq!(going.from(DVec3::ZERO), Way::standing(DVec3::ZERO));
    }

    #[test]
    fn what_lies_ahead_is_nearer_than_what_lies_behind_as_far_away() {
        let way = gone_for_a_second(60).from(DVec3::ZERO);

        assert!(way.passes(DVec3::X * 100.0) < 50.0);
        assert_eq!(way.passes(DVec3::X * -100.0), 100.0);
        assert_eq!(way.passes(DVec3::Z * 100.0), 100.0);
    }
}
