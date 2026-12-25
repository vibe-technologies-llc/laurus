use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::Link;

use super::{leading::Goes, lifts::Lift};

const SECONDS_TO_GET_ABOARD: f64 = 6.0;
const SECONDS_TO_GET_CLEAR: f64 = 6.0;
const SECONDS_A_RIDE_LASTS_AT_MOST: f64 = 60.0;
const LEAST_PACE_RECKONED_WITH: f64 = 0.2;
const DONE_WITHIN: f64 = 0.25;
const IN_ITS_PLACE_WITHIN: f64 = 0.05;
const OVER_THE_SILL_WITHIN: f64 = 0.15;
const SLOWS_WITHIN_SECONDS: f64 = 0.2;
const MORE_THAN_A_STEP: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Boards,
    Rides,
    Leaves,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub place: DVec2,
    stage: Stage,
    seconds: f64,
    seconds_aboard: f64,
}

pub struct Rides<'a> {
    pub entity: Entity,
    pub lift: Option<&'a Lift>,
    pub feet: DVec3,
    pub stands: bool,
    pub is_borne: bool,
    pub radius: f64,
    pub speed: f64,
    pub step: f64,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Rides<'_> {
    fn on_foot_to(&self, to: DVec2, stops_within: f64) -> Goes {
        let left = to - flat(self.feet);

        let wanted = if left.length() <= stops_within {
            DVec2::ZERO
        } else {
            left.normalize_or_zero() * self.speed.min(left.length() / SLOWS_WITHIN_SECONDS)
        };

        Goes::On {
            wanted,
            climbs: 0.0,
            leaps: 0.0,
        }
    }

    fn straight_to(&self, to: DVec2) -> Goes {
        Goes::On {
            wanted: (to - flat(self.feet)).normalize_or_zero() * self.speed,
            climbs: 0.0,
            leaps: 0.0,
        }
    }

    fn is_level_with(&self, end: DVec3) -> bool {
        (self.feet.y - end.y).abs() <= self.step + MORE_THAN_A_STEP
    }

    fn is_aboard(&self) -> bool {
        self.is_borne || self.lift.is_some_and(|lift| lift.is_under(self.feet))
    }

    fn over_the_sill(&self, lift: &Lift, end: DVec3) -> DVec2 {
        lift.at(lift.place_nearest(end, self.radius))
    }
}

impl Ride {
    pub const fn boards(place: DVec2) -> Self {
        Self {
            place,
            stage: Stage::Boards,
            seconds: 0.0,
            seconds_aboard: 0.0,
        }
    }

    pub const fn is_aboard_at(place: DVec2) -> Self {
        Self {
            stage: Stage::Rides,
            ..Self::boards(place)
        }
    }

    pub fn is_given_up(&self) -> bool {
        self.seconds_aboard > SECONDS_A_RIDE_LASTS_AT_MOST
    }

    pub fn is_ridden(&self) -> bool {
        self.stage == Stage::Rides
    }

    fn is_now(&mut self, stage: Stage) {
        if self.stage != stage {
            self.stage = stage;
            self.seconds = 0.0;
        }
    }

    pub fn goes(&mut self, link: &Link, rides: &Rides<'_>, seconds: f64) -> Goes {
        self.seconds += seconds;

        if rides.is_aboard() {
            self.is_now(Stage::Rides);
        } else if self.stage == Stage::Rides {
            self.is_now(Stage::Leaves);
        }

        match (self.stage, rides.lift) {
            (Stage::Leaves, _) => self.gets_clear(link, rides),
            (_, None) => Goes::Astray,
            (Stage::Boards, Some(lift)) => self.gets_aboard(link, lift, rides),

            (Stage::Rides, Some(lift)) => {
                self.seconds_aboard += seconds;

                self.stands_until_it_is_in(link, lift, rides)
            }
        }
    }

    fn gets_aboard(&self, link: &Link, lift: &Lift, rides: &Rides<'_>) -> Goes {
        let pace = rides.speed.max(LEAST_PACE_RECKONED_WITH);
        let far = lift.at(self.place).distance(flat(link.from));

        if self.seconds > SECONDS_TO_GET_ABOARD + far / pace {
            return Goes::Astray;
        }

        if !lift.is_in_at(link.from, rides.step) {
            return Goes::Back;
        }

        rides.straight_to(rides.over_the_sill(lift, link.from))
    }

    fn stands_until_it_is_in(&self, link: &Link, lift: &Lift, rides: &Rides<'_>) -> Goes {
        let Link { from, to, .. } = *link;

        let out = [Some(to), self.is_given_up().then_some(from)]
            .into_iter()
            .flatten()
            .find(|end| lift.is_in_at(*end, rides.step))
            .filter(|end| lift.is_let_off(rides.entity, *end));

        if let Some(end) = out {
            let sill = rides.over_the_sill(lift, end);
            let outward = (flat(end) - sill).normalize_or_zero();

            let is_over_it = (flat(rides.feet) - sill).dot(outward) >= -OVER_THE_SILL_WITHIN
                && (flat(rides.feet) - sill).perp_dot(outward).abs() <= OVER_THE_SILL_WITHIN;

            return rides.straight_to(if is_over_it { flat(end) } else { sill });
        }

        rides.on_foot_to(lift.at(self.place), IN_ITS_PLACE_WITHIN)
    }

    fn gets_clear(&self, link: &Link, rides: &Rides<'_>) -> Goes {
        let far = |end: DVec3| flat(end).distance(flat(rides.feet));

        let ends = [(link.to, Goes::Across), (link.from, self.once_back())];
        let nearest = ends
            .into_iter()
            .filter(|(end, _)| rides.is_level_with(*end))
            .min_by(|(one, _), (other, _)| far(*one).total_cmp(&far(*other)));

        match nearest {
            Some((end, then)) if rides.stands && far(end) <= DONE_WITHIN => then,
            _ if self.seconds > SECONDS_TO_GET_CLEAR => Goes::Astray,
            Some((end, _)) => rides.straight_to(flat(end)),
            None if rides.stands => Goes::Astray,
            None => rides.on_foot_to(flat(rides.feet), 0.0),
        }
    }

    fn once_back(&self) -> Goes {
        if self.is_given_up() {
            Goes::Astray
        } else {
            Goes::Back
        }
    }
}
