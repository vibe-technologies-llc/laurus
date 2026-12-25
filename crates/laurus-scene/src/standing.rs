use std::iter::successors;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    lifecycle::RemovedComponents,
    system::{Local, ParamSet, Query, Res, SystemParam},
    world::Ref,
};
use glam::{DVec3, EulerRot, Mat3, Quat, Vec3};

use crate::{
    at_rest::EvenAtRest,
    changed::Rows,
    clock::Clock,
    elsewhere::{Elsewhere, Found},
    parts::Place,
};

#[derive(Clone, Copy, Debug, PartialEq, Component)]
#[component(summary_tick)]
pub struct Standing {
    pub at: DVec3,
    pub turned: Mat3,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
#[component(summary_tick)]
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

const METRES_THAT_ARE_SEEN: f64 = 5e-4;
const DEGREES_THAT_ARE_SEEN: f32 = 0.005;
const SHARE_OF_A_SCALE_THAT_IS_SEEN: f32 = 1e-4;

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

    pub fn is_turned_as(&self, other: &Self) -> bool {
        [self.bearing, self.pitch, self.roll] == [other.bearing, other.pitch, other.roll]
    }

    pub fn is_seen_to_differ_from(&self, other: &Self) -> bool {
        let far = DVec3::from(self.at).distance(DVec3::from(other.at));
        let turned = [
            (self.bearing, other.bearing),
            (self.pitch, other.pitch),
            (self.roll, other.roll),
        ];
        let has_turned = turned.iter().any(|(one, other)| {
            let turned = (one - other + 180.0).rem_euclid(360.0) - 180.0;

            turned.abs() > DEGREES_THAT_ARE_SEEN
        });

        far > METRES_THAT_ARE_SEEN
            || has_turned
            || (self.scale - other.scale).abs() > other.scale.abs() * SHARE_OF_A_SCALE_THAT_IS_SEEN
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

type Held = (Entity, Ref<'static, Place>, Ref<'static, Between>);

#[derive(SystemParam)]
pub struct Moved<'w, 's> {
    elsewhere: Elsewhere<'w, 's>,
    between: Query<'w, 's, Held, EvenAtRest>,
    standing: Query<'w, 's, (Entity, Ref<'static, Standing>), EvenAtRest>,
    shown: Query<'w, 's, (&'static Place, &'static Between), EvenAtRest>,
    in_between: Local<'s, EntityHashSet>,
}

impl Moved<'_, '_> {
    pub fn found(&mut self) -> Found {
        let mut found = self.elsewhere.put();

        found.looked_at += self.stirred_between(&mut found.entities);
        found.looked_at += self.newly_standing(&mut found.entities);
        found.looked_at += self.in_between.len();

        let shown = &self.shown;

        self.in_between.retain(|entity| {
            let is_between = shown
                .get(*entity)
                .map(|(place, between)| between.before != *place);

            if is_between.unwrap_or(true) {
                found.entities.insert(*entity);
            }

            is_between.unwrap_or(false)
        });

        found
    }

    fn stirred_between(&mut self, moved: &mut EntityHashSet) -> usize {
        let mut looked_at = 0;

        for (entities, places, betweens) in self
            .between
            .contiguous_iter()
            .expect("parts stand in tables")
        {
            let (_, places) = Rows::changed_among(places);
            let (_, betweens) = Rows::changed_among(betweens);

            if places.is_none() && betweens.is_none() {
                continue;
            }

            looked_at += entities.len();

            for (row, entity) in entities.iter().enumerate() {
                if places.as_ref().is_some_and(|rows| rows.is_changed(row))
                    || betweens.as_ref().is_some_and(|rows| rows.is_changed(row))
                {
                    self.in_between.insert(*entity);
                }

                if betweens.as_ref().is_some_and(|rows| rows.is_changed(row)) {
                    moved.insert(*entity);
                }
            }
        }

        looked_at
    }

    fn newly_standing(&self, moved: &mut EntityHashSet) -> usize {
        let mut looked_at = 0;

        for (entities, standing) in self
            .standing
            .contiguous_iter()
            .expect("parts stand in tables")
        {
            let (_, Some(rows)) = Rows::changed_among(standing) else {
                continue;
            };

            looked_at += entities.len();
            moved.extend(
                entities
                    .iter()
                    .enumerate()
                    .filter(|(row, _)| rows.is_added(*row))
                    .map(|(_, entity)| *entity),
            );
        }

        looked_at
    }
}

#[derive(SystemParam)]
pub struct Forest<'w, 's> {
    above: Query<'w, 's, &'static ChildOf, EvenAtRest>,
    below: Query<'w, 's, &'static Children, EvenAtRest>,
    places: Query<'w, 's, (&'static Place, Option<&'static Between>), EvenAtRest>,
    clock: Res<'w, Clock>,
    standing: Query<'w, 's, &'static mut Standing, EvenAtRest>,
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
    mut found: ParamSet<'_, '_, (Moved<'_, '_>, Forest<'_, '_>)>,
    mut let_go: RemovedComponents<ChildOf>,
) {
    let mut moved = found.p0().found().entities;

    moved.extend(let_go.read());

    let mut forest = found.p1();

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

pub fn truly_standing<Named: Copy>(
    entity: Named,
    place: impl Fn(Named) -> Option<Place>,
    above: impl Fn(Named) -> Option<Named>,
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
