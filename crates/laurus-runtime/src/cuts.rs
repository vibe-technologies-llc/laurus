use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::DVec3;

const FASTEST_AN_EYE_IS_CARRIED: f64 = 340.0;
const LEAST_A_JUMP_GOES: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Take {
    pub cutscene: Entity,
    pub cut_to: Option<Entity>,
    pub is_coming_back: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looking {
    pub through: Option<Entity>,
    pub take: Option<Take>,
    pub from: DVec3,
    pub times_it_cut: u32,
    pub goes_over: bool,
    pub times_broken_off: u32,
}

impl Looking {
    fn is_of_the_take_of(&self, last: &Self) -> bool {
        self.take
            .zip(last.take)
            .is_some_and(|(now, last)| (now.cutscene, now.cut_to) == (last.cutscene, last.cut_to))
    }

    fn leaves_who_plays(&self) -> bool {
        self.take.is_none_or(|take| take.cut_to.is_none())
    }

    fn ends_with_who_plays(&self) -> bool {
        self.take.is_none_or(|take| take.is_coming_back)
    }

    fn is_carried_from(&self, last: &Self, passed: Duration) -> bool {
        let farthest = (FASTEST_AN_EYE_IS_CARRIED * passed.as_secs_f64()).max(LEAST_A_JUMP_GOES);
        let is_handed_over = (self.through == last.through || self.goes_over)
            && last.ends_with_who_plays()
            && self.leaves_who_plays();

        let has_cut = (self.times_broken_off != last.times_broken_off
            || (self.through == last.through && self.times_it_cut != last.times_it_cut))
            && (self.leaves_who_plays() || self.ends_with_who_plays());

        (self.is_of_the_take_of(last) || is_handed_over)
            && !has_cut
            && self.from.distance(last.from) <= farthest
    }
}

#[derive(Debug, Default)]
pub struct Cuts {
    last: Option<Looking>,
}

impl Cuts {
    pub fn is_one_to(&mut self, now: Looking, passed: Duration) -> bool {
        self.last
            .replace(now)
            .is_some_and(|last| !now.is_carried_from(&last, passed))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy_ecs::entity::Entity;
    use glam::DVec3;

    use super::{Cuts, Looking};

    const A_FRAME: Duration = Duration::from_millis(16);

    fn through(eyes: u32, from: DVec3) -> Looking {
        Looking {
            through: Entity::from_raw_u32(eyes),
            take: None,
            from,
            times_it_cut: 0,
            goes_over: false,
            times_broken_off: 0,
        }
    }

    #[test]
    fn an_eye_that_walks_drives_or_flies_is_never_cut() {
        let mut cuts = Cuts::default();

        for metres in [0.0, 0.02, 0.5, 2.0, 7.0] {
            assert!(!cuts.is_one_to(through(1, DVec3::X * metres), A_FRAME));
        }
    }

    #[test]
    fn a_step_across_the_world_is_a_cut_and_the_frame_after_it_is_not() {
        let mut cuts = Cuts::default();
        let there = through(1, DVec3::new(40.0, 0.0, -12.0));

        assert!(!cuts.is_one_to(through(1, DVec3::ZERO), A_FRAME));
        assert!(cuts.is_one_to(there, A_FRAME));
        assert!(!cuts.is_one_to(there, A_FRAME));
    }

    #[test]
    fn looking_through_other_eyes_is_a_cut_however_near_they_stand() {
        let mut cuts = Cuts::default();
        let flying = Looking {
            through: None,
            take: None,
            from: DVec3::ZERO,
            times_it_cut: 0,
            goes_over: false,
            times_broken_off: 0,
        };

        assert!(!cuts.is_one_to(through(1, DVec3::ZERO), A_FRAME));
        assert!(cuts.is_one_to(through(2, DVec3::ZERO), A_FRAME));
        assert!(cuts.is_one_to(flying, A_FRAME));
    }

    #[test]
    fn an_eye_that_says_it_cut_is_cut_however_near_and_once() {
        let mut cuts = Cuts::default();
        let cut = Looking {
            times_it_cut: 1,
            ..through(1, DVec3::X)
        };

        assert!(!cuts.is_one_to(through(1, DVec3::ZERO), A_FRAME));
        assert!(cuts.is_one_to(cut, A_FRAME));
        assert!(!cuts.is_one_to(cut, A_FRAME));
    }

    #[test]
    fn a_view_gone_over_to_is_no_cut_until_that_is_broken_off() {
        let mut cuts = Cuts::default();
        let over = Looking {
            goes_over: true,
            times_it_cut: 3,
            ..through(2, DVec3::X)
        };
        let broken_off = Looking {
            times_broken_off: 1,
            ..through(2, DVec3::X)
        };

        assert!(!cuts.is_one_to(through(1, DVec3::ZERO), A_FRAME));
        assert!(!cuts.is_one_to(over, A_FRAME));
        assert!(!cuts.is_one_to(over, A_FRAME));
        assert!(cuts.is_one_to(broken_off, A_FRAME));
    }

    #[test]
    fn a_long_frame_carries_an_eye_as_far_as_its_time_allows() {
        let mut cuts = Cuts::default();

        assert!(!cuts.is_one_to(through(1, DVec3::ZERO), A_FRAME));
        assert!(!cuts.is_one_to(through(1, DVec3::X * 60.0), Duration::from_millis(500)));
        assert!(cuts.is_one_to(through(1, DVec3::ZERO), A_FRAME));
    }
}
