use std::iter::successors;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    lifecycle::RemovedComponents,
    query::{Added, Changed, Or},
    system::{ParamSet, Query, Res, SystemParam},
};
use glam::{DVec3, EulerRot, Mat3, Quat, Vec3};

use crate::{clock::Clock, parts::Place};

#[derive(Clone, Copy, Debug, PartialEq, Component)]
#[component(summary_tick)]
pub struct Standing {
    pub at: DVec3,
    pub turned: Mat3,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Between {
    pub before: Place,
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            at: DVec3::ZERO,
            turned: Mat3::IDENTITY,
        }
    }
}

impl Place {
    pub fn turned(&self) -> Mat3 {
        Mat3::from_euler(
            EulerRot::YXZ,
            -self.bearing.to_radians(),
            self.pitch.to_radians(),
            -self.roll.to_radians(),
        )
    }

    #[must_use]
    pub fn turned_to(mut self, turned: Mat3) -> Self {
        let (bearing, pitch, roll) = turned.to_euler(EulerRot::YXZ);

        self.bearing = (-bearing).to_degrees();
        self.pitch = pitch.to_degrees();
        self.roll = (-roll).to_degrees();
        self
    }
}

impl Standing {
    #[must_use]
    pub fn with(&self, place: &Place) -> Self {
        self.holding(DVec3::from(place.at), place.turned() * place.scale)
    }

    #[must_use]
    pub fn with_one_between(&self, before: &Place, after: &Place, share: f32) -> Self {
        let turned = Quat::from_mat3(&before.turned())
            .slerp(Quat::from_mat3(&after.turned()), share)
            .normalize();
        let scale = before.scale + (after.scale - before.scale) * share;
        let at = DVec3::from(before.at).lerp(DVec3::from(after.at), f64::from(share));

        self.holding(at, Mat3::from_quat(turned) * scale)
    }

    #[must_use]
    pub fn place_of(&self, other: &Self) -> Place {
        let scale = self.scale();
        let back = self.turned.transpose() * (1.0 / (scale * scale));
        let at = back.as_dmat3() * (other.at - self.at);
        let within = other.scale() / scale;

        Place {
            at: at.to_array(),
            scale: within,
            ..Place::default()
        }
        .turned_to(back * other.turned * (1.0 / within))
    }

    #[must_use]
    pub fn with_what_is_shown(
        &self,
        place: &Place,
        between: Option<&Between>,
        share_of_a_step: f32,
    ) -> Self {
        match between {
            Some(between) if between.before != *place => {
                self.with_one_between(&between.before, place, share_of_a_step)
            }

            _ => self.with(place),
        }
    }

    fn holding(&self, at: DVec3, turned: Mat3) -> Self {
        Self {
            at: self.at + self.turned.as_dmat3() * at,
            turned: self.turned * turned,
        }
    }

    pub fn point(&self, at: Vec3) -> DVec3 {
        self.at + (self.turned * at).as_dvec3()
    }

    pub fn toward(&self, direction: Vec3) -> Vec3 {
        (self.turned * direction).normalize_or(direction)
    }

    pub fn scale(&self) -> f32 {
        self.turned.x_axis.length()
    }
}

type Moved = Or<(
    Changed<Place>,
    Changed<ChildOf>,
    Changed<Between>,
    Added<Standing>,
)>;
type Moving<'a> = (Entity, &'a Place, &'a Between);

#[derive(SystemParam)]
pub struct Forest<'w, 's> {
    above: Query<'w, 's, &'static ChildOf>,
    below: Query<'w, 's, &'static Children>,
    places: Query<'w, 's, (&'static Place, Option<&'static Between>)>,
    clock: Res<'w, Clock>,
    standing: Query<'w, 's, &'static mut Standing>,
}

impl Forest<'_, '_> {
    fn has_moved_below(&self, entity: Entity, moved: &EntityHashSet) -> bool {
        self.above
            .iter_ancestors(entity)
            .any(|above| moved.contains(&above))
    }

    fn stand(&mut self, top: Entity) {
        let mut to_stand = vec![(top, self.under(top))];

        while let Some((entity, under)) = to_stand.pop() {
            let stands = self.places.get(entity).map_or(under, |(place, between)| {
                under.with_what_is_shown(place, between, self.clock.share_of_a_step)
            });

            if let Ok(mut standing) = self.standing.get_mut(entity)
                && *standing != stands
            {
                *standing = stands;
            }

            to_stand.extend(
                self.below
                    .get(entity)
                    .into_iter()
                    .flatten()
                    .map(|child| (*child, stands)),
            );
        }
    }

    fn under(&self, entity: Entity) -> Standing {
        self.above
            .get(entity)
            .ok()
            .and_then(|above| self.standing.get(above.parent()).ok())
            .copied()
            .unwrap_or_default()
    }
}

pub fn everything_stands(
    mut found: ParamSet<'_, '_, (Query<Entity, Moved>, Query<Moving<'_>>, Forest<'_, '_>)>,
    mut let_go: RemovedComponents<ChildOf>,
) {
    let mut moved: EntityHashSet = found.p0().iter().chain(let_go.read()).collect();

    moved.extend(
        found
            .p1()
            .iter()
            .filter(|(_, place, between)| between.before != **place)
            .map(|(entity, ..)| entity),
    );

    let mut forest = found.p2();

    for entity in &moved {
        if !forest.has_moved_below(*entity, &moved) {
            forest.stand(*entity);
        }
    }
}

pub fn remembers_where_it_was(mut moving: Query<'_, '_, (&Place, &mut Between)>) {
    for (place, mut between) in &mut moving {
        if between.before != *place {
            between.before = place.clone();
        }
    }
}

pub fn truly_standing(
    entity: Entity,
    place: impl Fn(Entity) -> Option<Place>,
    above: impl Fn(Entity) -> Option<Entity>,
) -> Standing {
    let places: Vec<Place> = successors(Some(entity), |entity| above(*entity))
        .filter_map(place)
        .collect();

    places
        .iter()
        .rev()
        .fold(Standing::default(), |under, place| under.with(place))
}

#[cfg(test)]
mod tests;
