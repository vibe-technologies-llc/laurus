use glam::{DVec2, DVec3};

use crate::{
    footing::{Toll, Tolls},
    ropes::Hanging,
    tile::TileAt,
};

const FALLS_AS_ON_EARTH: f64 = 9.81;
const METRES_A_CLIMB_COSTS_FOR_EACH: f64 = 2.0;
const METRES_A_CLIMB_UP_A_ROPE_COSTS_FOR_EACH: f64 = 3.0;
const METRES_MORE_FOR_A_ROPE: f64 = 4.0;
const METRES_MORE_FOR_LEAVING_THE_GROUND: f64 = 1.0;
const METRES_MORE_FOR_A_LEAP: f64 = 2.0;
pub(crate) const METRES_A_PASSAGE_COSTS: f64 = 1.0;
const SECONDS_A_LIFT_IS_USUALLY_WAITED_FOR: f64 = 10.0;
const METRES_A_LIFT_USUALLY_GOES_IN_A_SECOND: f64 = 1.0;
const METRES_WALKED_IN_A_SECOND_OF_IT: f64 = 1.4;
const ANYONE_WHO_LEAPS_FALLS: f64 = 0.6;
const CLEARED_BY: f64 = 0.08;
const PACE_KEPT_FOR_A_LEAP: f64 = 1.1;
const FORGIVEN_OF_A_HEIGHT: f64 = 0.05;
const METRES_KEPT_OFF_A_PLACE: f64 = 0.6;
const METRES_UP_OR_DOWN_THAT_ARE_ELSEWHERE: f64 = 1.5;
const METRES_MORE_FOR_GOING_BY_A_PLACE_KEPT_OFF: f64 = 100.0;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum By {
    Walk,
    Door,
    Climb,
    Drop,
    Leap,
    Vault,
    Lift,
    Rope,
    Passage,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkId {
    Laid { tile: TileAt, number: u32 },
    Placed(u64),
    Hung { rope: u64, number: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub at: DVec3,
    pub across: f64,
    pub below: f64,
    pub above: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sought {
    pub from: End,
    pub to: End,
    pub by: By,
    pub over: f64,
    pub costs: f64,
    pub goes_back: bool,
    pub in_front_at: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub id: LinkId,
    pub from: DVec3,
    pub to: DVec3,
    pub by: By,
    pub over: f64,
    pub costs: f64,
    pub in_front_at: Option<f64>,
    pub hangs: Option<Hanging>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Able {
    pub climbs: bool,
    pub drops: f64,
    pub leaps: f64,
    pub falls: f64,
    pub runs: f64,
    pub vaults: f64,
    pub keeps_from: Vec<LinkId>,
    pub keeps_off: Vec<DVec3>,
    pub tolls: Tolls,
    pub ropes: Toll,
}

impl Default for Able {
    fn default() -> Self {
        Self {
            climbs: false,
            drops: 0.0,
            leaps: 0.0,
            falls: FALLS_AS_ON_EARTH,
            runs: 0.0,
            vaults: 0.0,
            keeps_from: Vec::new(),
            keeps_off: Vec::new(),
            tolls: Tolls::default(),
            ropes: Toll::Times(1.0),
        }
    }
}

impl Link {
    pub fn along(&self) -> DVec2 {
        DVec2::new(self.to.x - self.from.x, self.to.z - self.from.z)
    }

    pub fn rises(&self) -> f64 {
        self.to.y - self.from.y
    }

    pub(crate) fn costing(self, more: f64) -> Self {
        let far = self.from.distance(self.to);

        let costs = match self.by {
            By::Walk => far,
            By::Passage => METRES_A_PASSAGE_COSTS,

            By::Climb => {
                self.along().length()
                    + self.rises().abs() * METRES_A_CLIMB_COSTS_FOR_EACH
                    + METRES_MORE_FOR_LEAVING_THE_GROUND
            }

            By::Rope => {
                self.along().length()
                    + self.rises().abs() * METRES_A_CLIMB_UP_A_ROPE_COSTS_FOR_EACH
                    + METRES_MORE_FOR_A_ROPE
            }

            By::Door | By::Drop | By::Vault => far + METRES_MORE_FOR_LEAVING_THE_GROUND,
            By::Leap => far + METRES_MORE_FOR_A_LEAP,

            By::Lift => {
                let rides = far / METRES_A_LIFT_USUALLY_GOES_IN_A_SECOND;

                (SECONDS_A_LIFT_IS_USUALLY_WAITED_FOR + rides) * METRES_WALKED_IN_A_SECOND_OF_IT
            }
        };

        Self {
            costs: costs + more.max(0.0),
            ..self
        }
    }

    pub(crate) fn turned_back(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            ..self
        }
    }
}

impl Able {
    pub fn leaves_the_ground(&self) -> bool {
        self.drops > 0.0 || self.leaps > 0.0 || self.vaults > 0.0
    }

    pub fn seconds_in_the_air(&self, up: f64, rises: f64) -> Option<f64> {
        let left = up * up - 2.0 * self.falls * rises;

        (up > 0.0 && self.falls > 0.0 && left >= 0.0).then(|| (up + left.sqrt()) / self.falls)
    }

    pub fn seconds_until_level(&self, goes_up: f64, rises: f64) -> Option<f64> {
        let left = goes_up * goes_up - 2.0 * self.falls * rises;

        (self.falls > 0.0 && left >= 0.0)
            .then(|| (goes_up + left.sqrt()) / self.falls)
            .filter(|seconds| *seconds >= 0.0)
    }

    pub fn pace_of_a_leap(&self, link: &Link) -> Option<f64> {
        let rises = link.rises();
        let in_the_air = self.seconds_in_the_air(self.leaps, rises + CLEARED_BY)?;

        let pace = link.along().length() / in_the_air * PACE_KEPT_FOR_A_LEAP;
        let gets_over = self.leaps.powi(2) >= 2.0 * self.falls * link.over;
        let falls_no_further = -rises <= self.drops.max(ANYONE_WHO_LEAPS_FALLS);

        (gets_over && falls_no_further && pace <= self.runs).then_some(pace)
    }

    pub(crate) fn shuns(&self, from: DVec3, to: DVec3) -> f64 {
        let along = to - from;

        let goes_by = self
            .keeps_off
            .iter()
            .filter(|place| {
                let share = ((**place - from).dot(along)
                    / along.length_squared().max(f64::MIN_POSITIVE))
                .clamp(0.0, 1.0);
                let nearest = from + along * share;

                share > 0.0
                    && nearest.with_y(0.0).distance(place.with_y(0.0)) < METRES_KEPT_OFF_A_PLACE
                    && (nearest.y - place.y).abs() < METRES_UP_OR_DOWN_THAT_ARE_ELSEWHERE
            })
            .count();

        goes_by as f64 * METRES_MORE_FOR_GOING_BY_A_PLACE_KEPT_OFF
    }

    fn climbs_the_rope_of(&self, link: &Link) -> bool {
        let Some(hangs) = link.hangs.filter(|_| self.climbs) else {
            return false;
        };
        let Some(in_the_air) = self.seconds_in_the_air(self.leaps, CLEARED_BY) else {
            return false;
        };

        let farthest = self.runs * in_the_air / PACE_KEPT_FOR_A_LEAP;
        let is_leapt_to = [link.from, link.to]
            .iter()
            .all(|end| hangs.aside(*end).length() <= farthest);
        let is_reached = self.leaps.powi(2) >= 2.0 * self.falls * link.over;

        self.ropes != Toll::Never && is_leapt_to && is_reached
    }

    pub(crate) fn costs_of(&self, link: &Link) -> f64 {
        match self.ropes {
            Toll::Times(times) if link.by == By::Rope => {
                (link.costs * times).max(link.from.distance(link.to))
            }

            _ => link.costs,
        }
    }

    pub fn crosses(&self, link: &Link) -> bool {
        let can = match link.by {
            By::Walk | By::Door | By::Lift | By::Passage => true,
            By::Climb => self.climbs,
            By::Drop => self.drops > 0.0 && -link.rises() <= self.drops + FORGIVEN_OF_A_HEIGHT,
            By::Leap => self.pace_of_a_leap(link).is_some(),
            By::Vault => self.vaults > 0.0 && link.over <= self.vaults,
            By::Rope => self.climbs_the_rope_of(link),
        };

        can && !self.keeps_from.contains(&link.id)
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{Able, By, Link, LinkId};

    fn link(by: By, to: [f64; 3]) -> Link {
        Link {
            id: LinkId::Placed(1),
            from: DVec3::ZERO,
            to: DVec3::from(to),
            by,
            over: if by == By::Leap { 0.0 } else { 0.8 },
            costs: 0.0,
            in_front_at: None,
            hangs: None,
        }
    }

    #[test]
    fn no_link_costs_less_than_the_way_through_the_air() {
        for by in [
            By::Walk,
            By::Door,
            By::Climb,
            By::Drop,
            By::Leap,
            By::Vault,
            By::Lift,
            By::Rope,
        ] {
            for to in [[1.0, 0.0, 0.0], [0.1, 3.0, 0.0], [2.0, -4.0, 1.0]] {
                let link = link(by, to).costing(-3.0);

                assert!(link.costs >= link.from.distance(link.to), "{link:?}");
            }
        }
    }

    #[test]
    fn a_passage_costs_a_short_walk_however_far_it_leads() {
        for to in [[1.0, 0.0, 0.0], [900.0, 30.0, -400.0]] {
            let link = link(By::Passage, to).costing(2.0);

            assert!((link.costs - 3.0).abs() < 1e-12, "{link:?}");
            assert!(Able::default().crosses(&link));
        }
    }

    #[test]
    fn each_kind_of_link_is_for_who_can_and_none_for_who_only_walks() {
        let walks = Able::default();
        let climbs = Able {
            climbs: true,
            ..Able::default()
        };
        let drops = Able {
            drops: 2.0,
            ..Able::default()
        };
        let vaults = Able {
            vaults: 0.9,
            ..Able::default()
        };

        let up = link(By::Climb, [0.8, 3.0, 0.0]);
        let down = link(By::Drop, [0.8, -1.9, 0.0]);
        let far_down = link(By::Drop, [0.8, -2.5, 0.0]);
        let over = link(By::Vault, [1.2, 0.0, 0.0]);

        assert!(walks.crosses(&link(By::Door, [1.0, 0.0, 0.0])));
        assert!(walks.crosses(&link(By::Lift, [1.0, 9.0, 0.0])));
        assert!([&up, &down, &over].iter().all(|link| !walks.crosses(link)));
        assert!(climbs.crosses(&up) && !climbs.crosses(&down));
        assert!(drops.crosses(&down) && !drops.crosses(&far_down));
        assert!(vaults.crosses(&over));
        assert!(
            !Able {
                vaults: 0.7,
                ..vaults
            }
            .crosses(&over)
        );
        assert!(
            !Able {
                keeps_from: vec![LinkId::Placed(1)],
                ..climbs
            }
            .crosses(&up)
        );
    }

    #[test]
    fn a_leap_is_as_wide_as_one_runs_and_as_high_as_one_leaps() {
        let leaps = Able {
            leaps: 4.0,
            runs: 4.0,
            ..Able::default()
        };

        let pace = leaps
            .pace_of_a_leap(&link(By::Leap, [2.0, 0.0, 0.0]))
            .expect("two metres are leapt");

        assert!((2.4..3.2).contains(&pace), "{pace}");
        assert!(!leaps.crosses(&link(By::Leap, [4.0, 0.0, 0.0])));
        assert!(leaps.crosses(&link(By::Leap, [1.5, 0.6, 0.0])));
        assert!(!leaps.crosses(&link(By::Leap, [1.5, 0.9, 0.0])));
        assert!(!leaps.crosses(&link(By::Leap, [1.5, -2.0, 0.0])));
        assert!(
            Able {
                drops: 2.0,
                ..leaps
            }
            .crosses(&link(By::Leap, [1.5, -2.0, 0.0]))
        );
    }
}
