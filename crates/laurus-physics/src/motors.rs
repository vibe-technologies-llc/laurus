use rapier3d_f64::prelude::{GenericJoint, JointAxis, MotorModel, RigidBodyHandle};

use crate::{physics::Physics, resting::METRES_A_SECOND_THAT_COUNT_AS_STILL};

const FULL_STRENGTH_IS_REACHED_AT: f64 = 0.02;
const SHARE_OF_ITS_SPEED_THAT_COUNTS_AS_STILL: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seeks {
    MetresASecond(f64),
    RadiansASecond(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motor {
    seeks: Seeks,
    strength: f64,
}

impl Seeks {
    fn axis(self) -> JointAxis {
        match self {
            Self::MetresASecond(_) => JointAxis::LinX,
            Self::RadiansASecond(_) => JointAxis::AngX,
        }
    }

    fn speed(self) -> f64 {
        match self {
            Self::MetresASecond(speed) | Self::RadiansASecond(speed) => speed,
        }
    }

    fn at_the_rim_of(self, reach: f64) -> f64 {
        match self {
            Self::MetresASecond(speed) => speed.abs(),
            Self::RadiansASecond(speed) => speed.abs() * reach,
        }
    }
}

impl Motor {
    pub fn seeking(seeks: Seeks, strength: f64) -> Option<Self> {
        (strength > 0.0).then_some(Self { seeks, strength })
    }

    pub fn drives(&self, joint: &mut GenericJoint) {
        let axis = self.seeks.axis();

        joint
            .set_motor_model(axis, MotorModel::ForceBased)
            .set_motor_velocity(
                axis,
                self.seeks.speed(),
                self.strength / FULL_STRENGTH_IS_REACHED_AT,
            )
            .set_motor_max_force(axis, self.strength);
    }

    fn is_a_brake(&self) -> bool {
        self.seeks.speed() == 0.0
    }
}

impl Physics {
    pub(crate) fn keeps_driving(&mut self, bodies: [RigidBodyHandle; 2], motor: &Motor) {
        if motor.is_a_brake() {
            return;
        }

        for body in bodies {
            let reach = self
                .world
                .bodies
                .get(body)
                .map(|body| body.mass_properties().max_extent())
                .filter(|reach| *reach > 0.0);
            let driven = reach.map_or(f64::MAX, |reach| motor.seeks.at_the_rim_of(reach));

            self.sleeps_below(
                body,
                (driven * SHARE_OF_ITS_SPEED_THAT_COUNTS_AS_STILL)
                    .min(METRES_A_SECOND_THAT_COUNT_AS_STILL),
            );
        }
    }
}
