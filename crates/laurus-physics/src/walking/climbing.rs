use glam::{DQuat, DVec3};
use rapier3d_f64::prelude::{ColliderHandle, Ray};

use super::{
    KEPT_FROM_WHAT_IS_MET, LEAST_DEPTH_THAT_MATTERS, LEAST_OF_AN_EDGE_LANDED_ON, Landed,
    STARTED_BEHIND, Walk,
};
use crate::{
    around::{Bar, Meeting},
    form::vector,
    physics,
};

const REACH_OF_A_HAND: f64 = 0.2;
const HELD_A_LITTLE_OFF: f64 = 0.005;
const HIGHER_THAN_A_STEP: f64 = 0.15;
const FELT_FOR_OVER_AN_EDGE: f64 = 0.1;
const LEAST_SHARE_OF_A_WISH: f64 = 0.5;
const SHARE_OF_A_PACE_CLIMBED: f64 = 0.5;
const WAYS_ALONG_AN_EDGE: [f64; 5] = [0.0, 0.6, -0.6, 1.2, -1.2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    ByAClimbedSolid,
    ByAnEdge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub held: Held,
    pub solid: ColliderHandle,
    pub into: DVec3,
    facing: DVec3,
}

fn straight_into(facing: DVec3) -> Option<DVec3> {
    (-facing).with_y(0.0).try_normalize()
}

impl Hold {
    pub fn speed(&self, wanted: DVec3) -> f64 {
        let most = wanted.length();
        let up = (wanted.y + wanted.dot(self.into)).clamp(-most, most);

        match self.held {
            Held::ByAClimbedSolid => up * SHARE_OF_A_PACE_CLIMBED,
            Held::ByAnEdge => up,
        }
    }

    pub fn lets_go_by_itself(&self, wanted: DVec3) -> bool {
        self.held == Held::ByAnEdge && self.speed(wanted) <= 0.0
    }
}

impl Walk<'_> {
    pub fn has_room(&self, middle: DVec3) -> bool {
        let bar = Bar::upright(middle, self.half_its_height, self.round);

        self.around
            .deepest(&bar)
            .is_none_or(|(_, depth)| depth <= LEAST_DEPTH_THAT_MATTERS)
    }

    pub fn highest_edge_out_of(&self, surface: f64) -> f64 {
        surface + self.step + HIGHER_THAN_A_STEP
    }

    fn is_climbed(&self, hit: &Meeting) -> bool {
        self.queries
            .colliders
            .get(hit.solid)
            .is_some_and(|solid| physics::is_climbed(solid.user_data))
    }

    fn felt(&self, at: DVec3, into: DVec3, held: Held) -> Option<Meeting> {
        let half = match held {
            Held::ByAClimbedSolid => (self.half_its_height / 2.0).max(self.round),
            Held::ByAnEdge => self.half_its_height,
        };
        let bar = Bar::upright(
            at - DVec3::Y * (self.half_its_height - half),
            half,
            self.round,
        );

        self.around
            .met(
                &bar,
                into,
                -STARTED_BEHIND,
                REACH_OF_A_HAND,
                KEPT_FROM_WHAT_IS_MET,
            )
            .filter(|hit| held == Held::ByAnEdge || self.is_climbed(hit))
    }

    fn held_at(&self, at: DVec3, into: DVec3) -> Option<Hold> {
        let hit = self.felt(at, into, Held::ByAClimbedSolid)?;

        Some(Hold {
            held: Held::ByAClimbedSolid,
            solid: hit.solid,
            into,
            facing: hit.facing,
        })
    }

    pub fn held_behind(&self, at: DVec3, by: DVec3) -> Option<Hold> {
        self.held_at(at, -by.with_y(0.0).try_normalize()?)
    }

    pub fn held_ahead(
        &self,
        at: DVec3,
        wanted: DVec3,
        highest_edge: Option<f64>,
        may_climb: bool,
    ) -> Option<Hold> {
        let wish = wanted.with_y(0.0);
        let least = wish.length() * LEAST_SHARE_OF_A_WISH;

        self.met
            .iter()
            .filter(|hit| !self.is_walkable(hit.facing))
            .filter_map(|hit| Some((hit, straight_into(hit.facing)?)))
            .filter(|(_, into)| least > 0.0 && wish.dot(*into) >= least)
            .find_map(|(hit, into)| {
                if may_climb
                    && self.is_climbed(hit)
                    && let Some(hold) = self.held_at(at, into)
                {
                    return Some(hold);
                }

                let edge = Hold {
                    held: Held::ByAnEdge,
                    solid: hit.solid,
                    into,
                    facing: hit.facing,
                };

                highest_edge
                    .filter(|highest| self.has_an_edge(at, into, *highest))
                    .map(|_| edge)
            })
    }

    fn has_an_edge(&self, at: DVec3, into: DVec3, highest: f64) -> bool {
        let feet = at.y - self.half_its_height;
        let rise = highest - feet + STARTED_BEHIND;

        if rise <= 0.0 {
            return false;
        }

        let up = self
            .cast(at, DVec3::Y * rise)
            .map_or(rise, |hit| hit.far.max(0.0));
        let high = at + DVec3::Y * up;
        let over = into * FELT_FOR_OVER_AN_EDGE;

        if self.cast(high, over).is_some() {
            return false;
        }

        let landed = self.landed(high + over, up);

        landed.ground.is_some_and(|hit| {
            (feet..=highest).contains(&hit.at.y)
                && self.can_be_stood_on(&hit, landed.at)
                && !self.is_loose(hit.solid)
        })
    }

    pub fn climbs(&mut self, from: DVec3, hold: &Hold, rises: f64) -> (Landed, Option<Hold>) {
        let before = self.met.len();
        let along = DVec3::Y
            .reject_from_normalized(hold.facing)
            .normalize_or(DVec3::Y);

        let (at, _) = self.slid(from, along * rises, true);
        let in_the_air = Landed { at, ground: None };

        if rises < 0.0
            && let Some(ground) = self.ground_among(before, at)
        {
            return (
                Landed {
                    at,
                    ground: Some(ground),
                },
                None,
            );
        }

        let Some(felt) = self.felt(at, hold.into, hold.held) else {
            return (in_the_air, None);
        };
        let far = self
            .cast(at, hold.into * felt.far)
            .map_or(felt.far, |hit| hit.far.min(felt.far))
            - HELD_A_LITTLE_OFF;
        let at = at + hold.into * far;

        let is_over = rises > 0.0
            && felt.facing.y >= LEAST_OF_AN_EDGE_LANDED_ON
            && self.can_be_stood_on(&felt, at);

        if is_over {
            return (
                Landed {
                    at,
                    ground: Some(felt),
                },
                None,
            );
        }

        (
            Landed { at, ground: None },
            Some(Hold {
                held: hold.held,
                solid: felt.solid,
                into: straight_into(felt.facing).unwrap_or(hold.into),
                facing: felt.facing,
            }),
        )
    }

    pub fn ground_among(&self, before: usize, at: DVec3) -> Option<Meeting> {
        self.met[before..]
            .iter()
            .find(|hit| hit.facing.y >= LEAST_OF_AN_EDGE_LANDED_ON && self.can_be_stood_on(hit, at))
            .copied()
    }

    fn is_upon(&self, hit: &Meeting, middle: DVec3) -> bool {
        let down = Ray::new(vector(middle), vector(DVec3::NEG_Y));

        self.is_walkable(hit.facing)
            || self
                .queries
                .cast_ray(&down, self.half_its_height + self.step, true)
                .is_some()
    }

    pub fn on_foot_and_kept_from_edges(&mut self, from: DVec3, by: DVec3) -> Landed {
        let before = self.met.len();

        for turned in WAYS_ALONG_AN_EDGE {
            let landed = self.on_foot(from, DQuat::from_rotation_y(turned) * by * turned.cos());

            if landed
                .ground
                .is_some_and(|hit| self.is_upon(&hit, landed.at))
            {
                return landed;
            }

            self.met.truncate(before);
        }

        self.on_foot(from, DVec3::ZERO)
    }
}
