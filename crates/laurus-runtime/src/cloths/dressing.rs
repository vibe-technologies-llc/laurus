use std::sync::Arc;

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::World,
};
use glam::{Affine3A, DAffine3, DVec3, Vec3};
use laurus_asset::Rig;
use laurus_physics::{Capsule, Cloth, Holds, Pin, Wears, Weave, who_walks};
use laurus_scene::{Id, Model, Place, Standing, truly_standing};

use super::{Weaves, framed, it_and_all_above};
use crate::{
    motion::{Posture, stands_now},
    ragdolls::limbs_of,
};

const SHARE_OF_A_SCALE_THAT_IS_ROUNDING: f32 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Entity(Entity),
    Joint(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb {
    pub joint: usize,
    pub reaches: Vec3,
    pub round: f32,
}

pub struct Said {
    pub weave: Arc<Weave>,
    pub wears: Wears,
    pub figure: Option<Entity>,
    pub carrier: Entity,
    of: Entity,
    rig: Option<Arc<Rig>>,
    scale: f32,
    pins: Vec<(Entity, Pin)>,
    under_the_figure: Option<Standing>,
}

pub struct Dressing {
    pub said: Said,
    pub holds: Vec<Holds>,
    pub by: Vec<By>,
    pub limbs: Vec<Limb>,
    joints_at_rest: Vec<Affine3A>,
}

fn pins_below(world: &World, cloth: Entity) -> Vec<(Entity, Pin)> {
    let mut pins: Vec<(Option<&Id>, Entity, &Pin)> = world
        .get::<Children>(cloth)
        .into_iter()
        .flatten()
        .filter_map(|child| Some((world.get::<Id>(*child), *child, world.get::<Pin>(*child)?)))
        .collect();

    pins.sort_by_key(|(id, entity, _)| (*id, *entity));
    pins.into_iter()
        .map(|(_, entity, pin)| (entity, pin.clone()))
        .collect()
}

fn figure_above(world: &World, cloth: Entity) -> Option<Entity> {
    it_and_all_above(world, cloth).skip(1).find(|above| {
        world
            .get::<Posture>(*above)
            .is_some_and(|posture| !posture.stood().is_empty())
    })
}

fn stands_under(world: &World, entity: Entity, figure: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| {
            world
                .get::<ChildOf>(entity)
                .map(ChildOf::parent)
                .filter(|above| *above != figure)
        },
    )
}

impl Limb {
    pub fn at(&self, figure: &DAffine3, joint: Affine3A) -> Capsule {
        let scale = figure.matrix3.x_axis.length();

        Capsule::of_a_limb(
            &(*figure * joint.as_daffine3()),
            self.reaches,
            f64::from(self.round) * scale,
        )
    }
}

impl Said {
    pub fn of(world: &World, entity: Entity) -> Option<Self> {
        let cloth = world.get::<Cloth>(entity)?;
        let model = world.get::<Model>(entity)?;
        let weave = Arc::clone(world.resource::<Weaves>().of(&model.dress())?);
        let figure = figure_above(world, entity);
        let scale = stands_now(world, entity).scale();

        Some(Self {
            weave,
            wears: cloth.wears(scale),
            figure,
            carrier: figure.map_or(entity, |figure| who_walks(world, figure).unwrap_or(figure)),
            of: entity,
            rig: figure
                .and_then(|figure| world.get::<Posture>(figure))
                .map(|posture| Arc::clone(posture.rig())),
            scale,
            pins: pins_below(world, entity),
            under_the_figure: figure.map(|figure| stands_under(world, entity, figure)),
        })
    }

    pub fn holds_as(&self, other: &Self) -> bool {
        let same_rig = match (&self.rig, &other.rig) {
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            (None, None) => true,
            _ => false,
        };

        Arc::ptr_eq(&self.weave, &other.weave)
            && same_rig
            && self.figure == other.figure
            && self.carrier == other.carrier
            && (self.scale - other.scale).abs() <= self.scale * SHARE_OF_A_SCALE_THAT_IS_ROUNDING
            && self.pins == other.pins
            && self.under_the_figure == other.under_the_figure
    }
}

impl Dressing {
    pub fn as_said(world: &World, said: Said) -> Self {
        let joints = said
            .rig
            .as_ref()
            .map(|rig| rig.stands(&[]))
            .unwrap_or_default();
        let mut holds = Vec::new();
        let mut by = Vec::new();

        for (entity, pin) in &said.pins {
            let joint = said
                .rig
                .as_ref()
                .filter(|_| !pin.joint.is_empty())
                .and_then(|rig| rig.joint_named(&pin.joint));

            let (held_by, into_the_holder) = match (joint, &said.under_the_figure) {
                (Some(joint), Some(under)) => (
                    By::Joint(joint),
                    joints[joint].as_daffine3().inverse() * framed(under),
                ),

                _ => (By::Entity(*entity), DAffine3::IDENTITY),
            };

            if joint.is_none() && !pin.joint.is_empty() {
                tracing::warn!(
                    joint = pin.joint,
                    "a pin names a joint no figure above it has, so it holds where it stands"
                );
            }

            let [at, size] = [pin.at, pin.size].map(|three| DVec3::from(three).as_vec3());

            by.push(held_by);
            holds.push(Holds {
                least: at - size * 0.5,
                most: at + size * 0.5,
                into_the_holder,
            });
        }

        Self {
            limbs: said
                .figure
                .map_or_else(Vec::new, |figure| limbs_of(world, figure)),
            holds,
            by,
            said,
            joints_at_rest: joints,
        }
    }

    pub fn stands(&self, world: &World) -> DAffine3 {
        framed(&stands_now(world, self.said.of))
    }

    pub fn stood(&self, stands: impl Fn(Entity) -> DAffine3) -> Vec<DAffine3> {
        let figure = self.said.figure.map(&stands);

        self.by
            .iter()
            .map(|by| match by {
                By::Entity(pin) => stands(*pin),
                By::Joint(_) => figure.unwrap_or(DAffine3::IDENTITY),
            })
            .collect()
    }

    pub fn holders_at_rest(&self, stands: &[DAffine3]) -> Vec<DAffine3> {
        self.holders(stands, |joint| self.joints_at_rest[joint])
    }

    pub fn holders(
        &self,
        stands: &[DAffine3],
        joints: impl Fn(usize) -> Affine3A,
    ) -> Vec<DAffine3> {
        self.by
            .iter()
            .zip(stands)
            .map(|(by, stands)| match by {
                By::Entity(_) => *stands,
                By::Joint(joint) => *stands * joints(*joint).as_daffine3(),
            })
            .collect()
    }
}
