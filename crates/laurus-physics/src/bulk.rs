use bevy_ecs::{entity::Entity, world::World};
use glam::{DQuat, DVec3};
use laurus_scene::{Model, Strewn, Terrain};
use rapier3d_f64::prelude::{Aabb, ColliderBuilder, Pose, Shape, Vector};

use crate::{
    form::{Form, Forms, vector},
    hanging::{Hanging, would_be_a_body},
    parts::{Body, Solid, Walker},
    physics::{pose_of, turn_of, wide},
    sorting::{Looks, Made, has_no_inside_to_be_loose_by, middle_of, plain_shape_of},
};

const MOST_EDGES_TOLD_OF_A_HULL: usize = 2048;

#[derive(Clone, Debug, PartialEq)]
pub enum Contour {
    Box { half: DVec3 },
    Ball { round: f64 },
    Capsule { half: f64, round: f64 },
    Cylinder { half: f64, round: f64 },
    Edges(Vec<[DVec3; 2]>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bulk {
    pub at: DVec3,
    pub turned: DQuat,
    pub contour: Contour,
}

fn contour_of(shape: &dyn Shape) -> Option<Contour> {
    if let Some(cuboid) = shape.as_cuboid() {
        return Some(Contour::Box {
            half: wide(cuboid.half_extents),
        });
    }

    if let Some(ball) = shape.as_ball() {
        return Some(Contour::Ball { round: ball.radius });
    }

    if let Some(capsule) = shape.as_capsule() {
        return Some(Contour::Capsule {
            half: capsule.half_height(),
            round: capsule.radius,
        });
    }

    shape.as_cylinder().map(|cylinder| Contour::Cylinder {
        half: cylinder.half_height,
        round: cylinder.radius,
    })
}

fn edges_of(form: &Form, scale: f64) -> Option<Vec<[DVec3; 2]>> {
    let mut edges = Vec::new();

    for (pose, shape) in &form.parts {
        let hull = shape.as_convex_polyhedron()?;
        let points = hull.points();

        if edges.len() + hull.edges().len() > MOST_EDGES_TOLD_OF_A_HULL {
            return None;
        }

        edges.extend(hull.edges().iter().map(|edge| {
            edge.vertices
                .map(|corner| wide(*pose * points[corner as usize]) * scale)
        }));
    }

    Some(edges)
}

impl Bulk {
    fn standing(pose: Pose, contour: Contour) -> Self {
        Self {
            at: wide(pose.translation),
            turned: turn_of(pose),
            contour,
        }
    }

    fn around(form: &Form, stretched: DVec3, pose: Pose) -> Option<Self> {
        let around = form
            .parts
            .iter()
            .map(|(pose, shape)| shape.compute_aabb(pose))
            .reduce(|one, other| Aabb {
                mins: one.mins.min(other.mins),
                maxs: one.maxs.max(other.maxs),
            })?;
        let half = wide(around.half_extents()) * stretched;
        let middle: Vector = vector(wide(around.center()) * stretched);

        Some(Self::standing(
            pose * Pose::from_translation(middle),
            Contour::Box { half },
        ))
    }

    fn of_what_it_is_made(made: &Made<'_>, scale: f64, pose: Pose) -> Option<Self> {
        match made {
            Made::Plainly(solid) => {
                let shape = plain_shape_of(solid, scale)?;

                Some(Self::standing(pose, contour_of(&*shape)?))
            }

            Made::AsItsModel(form) => match edges_of(form, scale) {
                Some(edges) if !edges.is_empty() => {
                    Some(Self::standing(pose, Contour::Edges(edges)))
                }

                _ => Self::around(form, DVec3::splat(scale), pose),
            },

            Made::AsItsGround {
                form,
                across,
                rises,
            } => Self::around(form, DVec3::new(*across, *rises, *across) * scale, pose),

            Made::OfNothing => None,
        }
    }
}

pub fn bulk_of(world: &World, entity: Entity) -> Option<Bulk> {
    let standing = world.standing(entity);

    if let Some(walker) = world.get::<Walker>(entity) {
        let legs = ColliderBuilder::new(walker.capsule())
            .translation(middle_of(walker))
            .build();
        let pose = Pose::from_translation(vector(standing.at)) * *legs.position();

        return Some(Bulk::standing(pose, contour_of(legs.shape())?));
    }

    let solid = world.get::<Solid>(entity)?;
    let is_loose = world
        .itself_or_above(entity, |entity| would_be_a_body(world, entity))
        .filter(|bearer| world.get::<Walker>(*bearer).is_none())
        .and_then(|bearer| world.get::<Body>(bearer))
        .is_some_and(|body| !body.is_led());

    if world.get::<Strewn>(entity).is_some() || has_no_inside_to_be_loose_by(solid, is_loose) {
        return None;
    }

    let looks = Looks {
        model: world.get::<Model>(entity),
        terrain: world.get::<Terrain>(entity),
    };
    let made = Made::of(solid, looks, world.get_resource::<Forms>()?)?;

    Bulk::of_what_it_is_made(&made, f64::from(standing.scale()), pose_of(&standing))
}

pub fn all_one_with(world: &World, body: Entity) -> Vec<Entity> {
    let mut one_with_it = Vec::new();

    world.each_below(body, |entity| {
        let is_its_own = entity != body && would_be_a_body(world, entity);

        if !is_its_own {
            one_with_it.push(entity);
        }

        !is_its_own
    });

    one_with_it
}
