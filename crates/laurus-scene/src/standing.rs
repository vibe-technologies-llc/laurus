use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    lifecycle::RemovedComponents,
    query::{Added, Changed, Or},
    system::{ParamSet, Query, SystemParam},
};
use glam::{DVec3, EulerRot, Mat3, Vec3};

use crate::parts::Place;

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct Standing {
    pub at: DVec3,
    pub turned: Mat3,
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
        let within = self.turned.as_dmat3() * DVec3::from(place.at);

        Self {
            at: self.at + within,
            turned: self.turned * place.turned() * place.scale,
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

type Moved = Or<(Changed<Place>, Changed<ChildOf>, Added<Standing>)>;

#[derive(SystemParam)]
pub struct Forest<'w, 's> {
    above: Query<'w, 's, &'static ChildOf>,
    below: Query<'w, 's, &'static Children>,
    places: Query<'w, 's, &'static Place>,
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
            let stands = self
                .places
                .get(entity)
                .map_or(under, |place| under.with(place));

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
    mut found: ParamSet<'_, '_, (Query<Entity, Moved>, Forest<'_, '_>)>,
    mut let_go: RemovedComponents<ChildOf>,
) {
    let moved: EntityHashSet = found.p0().iter().chain(let_go.read()).collect();
    let mut forest = found.p1();

    for entity in &moved {
        if !forest.has_moved_below(*entity, &moved) {
            forest.stand(*entity);
        }
    }
}

#[cfg(test)]
mod tests;
