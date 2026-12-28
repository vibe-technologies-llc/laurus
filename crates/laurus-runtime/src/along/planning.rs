use std::thread::{Builder, JoinHandle};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_asset::MOST_IN_A_ROW;
use laurus_core::MOST_POINTS;
use laurus_scene::Standing;

use crate::{
    along::{
        Asked, METRES_BETWEEN_STATIONS, METRES_BETWEEN_STATIONS_ON_THE_GROUND, Plan,
        grounds::{GroundSetAside, Grounds, LiesOn},
    },
    error::{Error, Result},
};

const PLANS_WHAT_IS_LAID: &str = "laurus-along-plans";
const MOST_STEPS_PLANNED_IN_A_FRAME: f64 = 2048.0;
const STEPS_BETWEEN_POINTS: f64 = 64.0;
const STEPS_A_LOOK_AT_THE_GROUND: f64 = 2.0;
const STEPS_A_MODEL: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plans {
    InTheFrame,
    WhatIsLongOffTheFrame,
}

#[derive(Clone, Debug)]
pub struct Wish {
    pub asked: Asked,
    pub standing: Standing,
    pub lies_on: LiesOn,
}

pub struct Behind {
    pub wish: Wish,
    pub sent: Option<u64>,
}

pub struct Sent {
    pub entity: Entity,
    pub number: u64,
    pub wish: Wish,
    pub ground: Option<GroundSetAside>,
}

pub struct Planned {
    pub entity: Entity,
    pub number: u64,
    pub wish: Wish,
    pub plan: Plan,
}

pub type Planning = JoinHandle<Vec<Planned>>;

impl Wish {
    pub fn is_as(&self, other: &Self) -> bool {
        self.asked == other.asked
            && self.lies_on == other.lies_on
            && (!self.asked.is_grounded() || self.standing == other.standing)
    }

    pub fn differs_by_its_model_alone(&self, other: &Self) -> bool {
        self.asked != other.asked
            && self.lies_on == other.lies_on
            && self.asked.without_its_stock() == other.asked.without_its_stock()
    }

    pub fn planned(&self, grounds: &Grounds<'_>) -> Plan {
        self.asked
            .planned(|local| grounds.under(&self.standing, local))
    }
}

impl Sent {
    fn planned(self) -> Planned {
        let Self {
            entity,
            number,
            wish,
            ground,
        } = self;

        let ground = ground.map(GroundSetAside::sorted);
        let plan = wish
            .asked
            .planned(|local| ground.as_ref()?.under(&wish.standing, local));

        Planned {
            entity,
            number,
            wish,
            plan,
        }
    }
}

pub fn planned_off_the_frame(sent: Vec<Sent>) -> Result<Planning> {
    Builder::new()
        .name(PLANS_WHAT_IS_LAID.to_owned())
        .spawn(move || sent.into_iter().map(Sent::planned).collect())
        .map_err(|source| Error::NoThreadToReadOn { source })
}

impl Asked {
    fn metres_from_point_to_point(&self) -> f64 {
        let points: Vec<DVec3> = self
            .knots
            .iter()
            .take(MOST_POINTS)
            .map(|knot| knot.at)
            .filter(|at| at.is_finite())
            .collect();

        points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }

    fn steps_to_plan(&self) -> f64 {
        let metres = self.metres_from_point_to_point();
        let between_points = self.knots.len().min(MOST_POINTS) as f64 * STEPS_BETWEEN_POINTS;

        let drawn_out = |is_grounded: bool| {
            between_points
                + if is_grounded {
                    metres / METRES_BETWEEN_STATIONS_ON_THE_GROUND * STEPS_A_LOOK_AT_THE_GROUND
                } else {
                    metres / METRES_BETWEEN_STATIONS
                }
        };

        let row = self.row.as_ref().map(|row| {
            let models = (metres / f64::from(row.every))
                .min(MOST_IN_A_ROW as f64)
                .max(0.0);
            let steps_a_model = if row.grounded {
                STEPS_A_LOOK_AT_THE_GROUND
            } else {
                STEPS_A_MODEL
            };

            drawn_out(false) + models * steps_a_model
        });
        let profile = self
            .profile
            .as_ref()
            .map(|profile| drawn_out(profile.grounded));
        let moulding = self
            .moulding
            .as_ref()
            .map(|of| drawn_out(of.moulding.grounded));

        [row, profile, moulding].into_iter().flatten().sum()
    }

    pub fn is_long(&self) -> bool {
        self.steps_to_plan() > MOST_STEPS_PLANNED_IN_A_FRAME
    }
}
