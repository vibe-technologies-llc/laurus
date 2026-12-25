#[cfg(test)]
mod tests;

use std::mem;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    world::World as Entities,
};
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_render::EyeId;
use laurus_scene::{FACES_NOTHING, FACES_UPRIGHT, Sprite, Standing};

use crate::breaking::flat::Asunder;

const LEAST_SHARE_ACROSS_THAT_HAS_A_BEARING: f32 = 0.01;
const SHARE_NEARER_ANOTHER_EYE_HAS_TO_BE: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looker {
    Itself,
    Beside(EyeId),
}

#[derive(Clone, Copy, Debug, Default)]
struct Faced {
    eye: Option<Looker>,
    bearing: Option<Vec3>,
    turned: Option<Mat3>,
}

#[derive(Default)]
pub struct Facing {
    faced: EntityHashMap<Faced>,
    moved: Vec<Entity>,
    seen_as: Option<(bool, Vec<(Looker, DVec3)>)>,
}

fn level(direction: Vec3) -> Vec3 {
    Vec3::new(direction.x, 0.0, direction.z)
}

fn scale_of(turned: Mat3) -> Vec3 {
    let [across, up, out] = [turned.x_axis, turned.y_axis, turned.z_axis].map(Vec3::length);
    let across = if turned.determinant() < 0.0 {
        -across
    } else {
        across
    };

    Vec3::new(across, up, out)
}

fn roll_of(turned: Mat3) -> f32 {
    let forward = turned.z_axis.normalize_or(Vec3::Z);
    let up = turned.y_axis.normalize_or(Vec3::Y);
    let level_up = Vec3::Y - forward * forward.y;

    if level_up.length() < LEAST_SHARE_ACROSS_THAT_HAS_A_BEARING {
        return 0.0;
    }

    let level_up = level_up.normalize();

    forward.dot(level_up.cross(up)).atan2(level_up.dot(up))
}

fn turned_to(
    faces: &str,
    standing: &Standing,
    eye: DVec3,
    kept: Option<Vec3>,
) -> Option<(Mat3, Option<Vec3>)> {
    let toward = (eye - standing.at).try_normalize()?.as_vec3();
    let across = level(toward);
    let seen =
        (across.length() > LEAST_SHARE_ACROSS_THAT_HAS_A_BEARING).then(|| across.normalize());
    let bearing = seen.or(kept);

    let ahead = bearing.unwrap_or_else(|| level(standing.turned.z_axis).normalize_or(Vec3::Z));
    let right = Vec3::Y.cross(ahead);

    let basis = if faces == FACES_UPRIGHT {
        Mat3::from_cols(right, Vec3::Y, ahead)
    } else {
        let up = toward.cross(right).normalize();
        let rolled = Quat::from_axis_angle(toward, roll_of(standing.turned));

        Mat3::from_quat(rolled) * Mat3::from_cols(up.cross(toward), up, toward)
    };

    Some((
        basis * Mat3::from_diagonal(scale_of(standing.turned)),
        bearing,
    ))
}

fn chosen(
    eyes: &[(Looker, DVec3)],
    place: DVec3,
    before: Option<Looker>,
) -> Option<(Looker, DVec3)> {
    let away = |(_, at): &(Looker, DVec3)| at.distance_squared(place);

    let nearest = eyes
        .iter()
        .min_by(|one, other| away(one).total_cmp(&away(other)))?;
    let kept = eyes.iter().find(|(eye, _)| Some(*eye) == before);
    let margin = (1.0 + SHARE_NEARER_ANOTHER_EYE_HAS_TO_BE).powi(2);

    Some(
        *kept
            .filter(|kept| away(kept) <= away(nearest) * margin)
            .unwrap_or(nearest),
    )
}

impl Faced {
    fn turns(
        &mut self,
        (entities, entity): (&Entities, Entity),
        is_flat: bool,
        eyes: &[(Looker, DVec3)],
    ) -> bool {
        let Some((sprite, standing)) = entities
            .get::<Sprite>(entity)
            .zip(entities.get::<Standing>(entity))
        else {
            return false;
        };

        let turned = if is_flat {
            None
        } else {
            let Some((eye, at)) = chosen(eyes, standing.at, self.eye) else {
                return false;
            };
            let Some((turned, bearing)) = turned_to(&sprite.faces, standing, at, self.bearing)
            else {
                return false;
            };

            self.eye = Some(eye);
            self.bearing = bearing;

            Some(turned)
        };
        let is_otherwise = self.turned != turned;

        self.turned = turned;

        is_otherwise
    }
}

impl Facing {
    pub fn is_of_nothing(&self) -> bool {
        self.faced.is_empty()
    }

    pub fn follow(&mut self, entities: &Entities, entity: Entity) {
        let faces = entities
            .get::<Sprite>(entity)
            .is_some_and(|sprite| sprite.faces != FACES_NOTHING)
            && Asunder::of(entities, entity)
                .and_then(Asunder::piece)
                .is_none();

        if faces {
            self.faced.entry(entity).or_default();
            self.moved.push(entity);
        } else {
            self.forgets(entity);
        }
    }

    pub fn forgets(&mut self, entity: Entity) {
        self.faced.remove(&entity);
    }

    pub fn turned_of(&self, entity: Entity) -> Option<Mat3> {
        self.faced.get(&entity)?.turned
    }

    pub fn standing_of(&self, entity: Entity, standing: Standing) -> Standing {
        match self.turned_of(entity) {
            Some(turned) => Standing { turned, ..standing },
            None => standing,
        }
    }

    pub fn turn(
        &mut self,
        entities: &Entities,
        is_flat: bool,
        eyes: &[(Looker, DVec3)],
    ) -> Vec<Entity> {
        let moved = mem::take(&mut self.moved);
        let looks_as_before = self
            .seen_as
            .as_ref()
            .is_some_and(|(was_flat, before)| *was_flat == is_flat && before == eyes);

        let mut turned_otherwise = Vec::new();

        let mut turns = |entity: Entity, faced: &mut Faced| {
            if faced.turns((entities, entity), is_flat, eyes) {
                turned_otherwise.push(entity);
            }
        };

        if looks_as_before {
            for entity in moved {
                if let Some(faced) = self.faced.get_mut(&entity) {
                    turns(entity, faced);
                }
            }
        } else {
            for (entity, faced) in &mut self.faced {
                turns(*entity, faced);
            }

            self.seen_as = Some((is_flat, eyes.to_vec()));
        }

        turned_otherwise
    }
}
