use glam::{DMat3, DQuat, DVec3};
use rapier3d_f64::{
    math::Matrix,
    prelude::{ColliderHandle, MassProperties, RigidBodyHandle},
};

use crate::{
    form::vector,
    parts::Body,
    physics::{Physics, turn_of, wide},
};

const FARTHEST_A_MIDDLE_IS_SAID: f32 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Said {
    at: Option<[f32; 3]>,
    hard_to_turn: f32,
}

#[derive(Clone, Copy, Debug)]
enum Was {
    AsDense(f64),
    Weighed(MassProperties),
}

#[derive(Debug)]
pub(crate) struct Heavy {
    said: Said,
    was: Vec<(ColliderHandle, Was)>,
}

impl Said {
    fn of(body: &Body) -> Option<Self> {
        let said = Self {
            at: body.heavy_at.map(|at| {
                at.map(|part| part.clamp(-FARTHEST_A_MIDDLE_IS_SAID, FARTHEST_A_MIDDLE_IS_SAID))
            }),
            hard_to_turn: body.hard_to_turn,
        };
        let unsaid = Self {
            at: None,
            hard_to_turn: 1.0,
        };

        (said != unsaid).then_some(said)
    }

    fn middle(self, of_its_solids: DVec3, is_in_a_plane: bool) -> DVec3 {
        self.at.map_or(of_its_solids, |at| {
            let at = DVec3::from_array(at.map(f64::from));

            if is_in_a_plane {
                at.with_z(of_its_solids.z)
            } else {
                at
            }
        })
    }

    fn borne(self, solids: &MassProperties, is_in_a_plane: bool) -> (DVec3, DMat3) {
        let inertia = solids.reconstruct_inertia_matrix();
        let inertia = DMat3::from_cols(
            wide(inertia.x_axis),
            wide(inertia.y_axis),
            wide(inertia.z_axis),
        );

        (
            self.middle(wide(solids.local_com), is_in_a_plane),
            inertia * f64::from(self.hard_to_turn),
        )
    }
}

fn weighing(middle: DVec3, kilograms: f64, inertia: DMat3) -> MassProperties {
    let [x, y, z] = [inertia.x_axis, inertia.y_axis, inertia.z_axis].map(vector);

    MassProperties::with_inertia_matrix(vector(middle), kilograms, Matrix::from_cols(x, y, z))
}

pub(crate) fn as_said_of_a_ball(
    ball: MassProperties,
    as_written: &Body,
    is_in_a_plane: bool,
) -> MassProperties {
    Said::of(as_written).map_or(ball, |said| {
        let (middle, inertia) = said.borne(&ball, is_in_a_plane);

        weighing(middle, ball.mass(), inertia)
    })
}

impl Physics {
    pub(crate) fn weighs_as_its_solids_do(&mut self, body: RigidBodyHandle) {
        let Some(heavy) = self.heavy.get_mut(&body) else {
            return;
        };

        for (solid, was) in heavy.was.drain(..) {
            let Some(solid) = self.world.colliders.get_mut(solid) else {
                continue;
            };

            match was {
                Was::AsDense(density) => solid.set_density(density),
                Was::Weighed(weighed) => solid.set_mass_properties(weighed),
            }
        }
    }

    pub(crate) fn weighs_as_said(&mut self, handle: RigidBodyHandle, as_written: &Body) {
        let said = Said::of(as_written);
        let before = self.heavy.remove(&handle).map(|heavy| heavy.said);

        if let Some(said) = said {
            let was = self.bears_as_said(handle, said);

            self.heavy.insert(handle, Heavy { said, was });
        }

        let Some(body) = self.world.bodies.get_mut(handle) else {
            return;
        };

        let is_said_anew = said != before;

        if is_said_anew {
            body.wake_up(true);
        }

        if said.is_some() || before.is_some() {
            body.recompute_mass_properties_from_colliders(&self.world.colliders);
        }

        if is_said_anew {
            self.feels_what_it_touches_anew(handle);
        }
    }

    fn feels_what_it_touches_anew(&mut self, body: RigidBodyHandle) {
        let Some(body) = self.world.bodies.get(body) else {
            return;
        };

        for solid in body.colliders() {
            if let Some(solid) = self.world.colliders.get_mut(*solid)
                && let Some(stands) = solid.position_wrt_parent().copied()
            {
                solid.set_position_wrt_parent(stands);
            }
        }
    }

    fn bears_as_said(&mut self, body: RigidBodyHandle, said: Said) -> Vec<(ColliderHandle, Was)> {
        let Some(body) = self.world.bodies.get(body) else {
            return Vec::new();
        };
        let solids: Vec<_> = body
            .colliders()
            .iter()
            .filter_map(|handle| {
                let solid = self.world.colliders.get(*handle)?;
                let stands = *solid.position_wrt_parent()?;

                solid
                    .is_enabled()
                    .then(|| (*handle, stands, solid.mass_properties()))
            })
            .collect();

        let together = solids
            .iter()
            .fold(MassProperties::default(), |sum, (_, stands, weighed)| {
                sum + weighed.transform_by(stands)
            });
        let kilograms = together.mass();

        if kilograms <= 0.0 {
            return Vec::new();
        }

        let (middle, inertia) = said.borne(&together, self.plane.is_some());

        solids
            .into_iter()
            .filter_map(|(handle, stands, weighed)| {
                let solid = self.world.colliders.get_mut(handle)?;

                let density = solid.density();
                let was = if weighed == solid.shape().mass_properties(density) {
                    Was::AsDense(density)
                } else {
                    Was::Weighed(weighed)
                };

                let turned = DMat3::from_quat(turn_of(stands));
                let share = weighed.mass() / kilograms;
                let at = DQuat::inverse(turn_of(stands)) * (middle - wide(stands.translation));

                solid.set_mass_properties(weighing(
                    at,
                    weighed.mass(),
                    turned.transpose() * inertia * turned * share,
                ));

                Some((handle, was))
            })
            .collect()
    }
}
