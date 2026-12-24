use bevy_ecs::{entity::Entity, world::World};
use glam::{DQuat, DVec2, DVec3};
use laurus_scene::{FlatShape, Model, Standing, Strewn, Terrain, Tilemap};
use rapier3d_f64::prelude::{Aabb, Pose, Shape, Vector};

use crate::{
    breaking::Shard,
    cloth::Pin,
    form::{Form, Forms, LaidForm, vector},
    hanging::{Hanging, would_be_a_body},
    outline::Outline,
    parts::{Body, Solid, SolidByItself, Walker},
    physics::{pose_of, turn_of, wide},
    plane::Plane,
    sorting::{Looks, Made, has_no_inside_to_be_loose_by, legs_of, plain_shape_of},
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

fn edges_of_a_box(half: Vector) -> Vec<[Vector; 2]> {
    let [x, y, z] = half.to_array();
    let sides = [-1.0, 1.0];

    sides
        .into_iter()
        .flat_map(|one| sides.map(|other| [one, other]))
        .flat_map(|[one, other]| {
            [
                [-1.0, 1.0].map(|end| Vector::new(x * end, y * one, z * other)),
                [-1.0, 1.0].map(|end| Vector::new(x * one, y * end, z * other)),
                [-1.0, 1.0].map(|end| Vector::new(x * one, y * other, z * end)),
            ]
        })
        .collect()
}

fn edges_of(form: &Form, scale: f64) -> Option<Vec<[DVec3; 2]>> {
    let mut edges = Vec::new();

    for (pose, shape) in &form.parts {
        let of_this: Vec<[Vector; 2]> = if let Some(cuboid) = shape.as_cuboid() {
            edges_of_a_box(cuboid.half_extents)
        } else {
            let hull = shape.as_convex_polyhedron()?;
            let points = hull.points();

            hull.edges()
                .iter()
                .map(|edge| edge.vertices.map(|corner| points[corner as usize]))
                .collect()
        };

        if edges.len() + of_this.len() > MOST_EDGES_TOLD_OF_A_HULL {
            return None;
        }

        edges.extend(
            of_this
                .into_iter()
                .map(|edge| edge.map(|corner| wide(*pose * corner) * scale)),
        );
    }

    Some(edges)
}

fn edges_around(outline: &Outline, half_as_deep: f64, scale: f64) -> Option<Vec<[DVec3; 2]>> {
    let sides: Vec<[DVec2; 2]> = outline
        .sides(scale)
        .take(MOST_EDGES_TOLD_OF_A_HULL + 1)
        .collect();

    if sides.is_empty() {
        return None;
    }

    if sides.len() > MOST_EDGES_TOLD_OF_A_HULL {
        let [least, most] = outline.bounds().map(|corner| corner * scale);

        let corners = [
            least,
            DVec2::new(most.x, least.y),
            most,
            DVec2::new(least.x, most.y),
        ];

        return Some(
            (0..corners.len())
                .map(|at| [corners[at], corners[(at + 1) % corners.len()]])
                .map(|side| side.map(|corner| corner.extend(0.0)))
                .collect(),
        );
    }

    Some(
        sides
            .iter()
            .flat_map(|[from, to]| {
                [
                    [from.extend(half_as_deep), to.extend(half_as_deep)],
                    [from.extend(-half_as_deep), to.extend(-half_as_deep)],
                    [from.extend(-half_as_deep), from.extend(half_as_deep)],
                ]
            })
            .collect(),
    )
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

            Made::AsItsOutline { outline, solid } => Some(Self::standing(
                pose,
                Contour::Edges(edges_around(outline, solid.size[2] / 2.0 * scale, scale)?),
            )),

            Made::OfNothing => None,
        }
    }
}

impl Pin {
    fn holds_within(&self, standing: &Standing) -> Bulk {
        let half = DVec3::from(self.size) * 0.5 * f64::from(standing.scale());

        Bulk {
            at: standing.point(DVec3::from(self.at).as_vec3()),
            turned: turn_of(pose_of(standing)),
            contour: Contour::Box { half },
        }
    }
}

pub fn bulk_of(world: &World, entity: Entity) -> Option<Bulk> {
    let standing = world.standing(entity);

    if let Some(walker) = world.get::<Walker>(entity) {
        let (shape, middle) = legs_of(walker, Plane::of_the_world(world));
        let pose = Pose::from_translation(vector(standing.at) + middle);

        return Some(Bulk::standing(pose, contour_of(&*shape)?));
    }

    let Some(solid) = Solid::of(world, entity) else {
        let pin = world.get::<Pin>(entity)?;

        return Some(pin.holds_within(&standing));
    };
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
        laid: world.get::<LaidForm>(entity),
        is_by_itself: world.get::<SolidByItself>(entity).is_some(),
        tilemap: world.get::<Tilemap>(entity),
        shape: world.get::<FlatShape>(entity),
        shard: world.get::<Shard>(entity),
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
