use std::{collections::HashSet, sync::Arc};

use bevy_ecs::world::World;
use rapier3d_f64::{
    parry::shape::HeightFieldCellStatus,
    prelude::{Collider, RigidBody, Shape, SharedShape, TypedShape},
};

use crate::{form::Forms, physics::Physics};

#[derive(Default)]
struct Weighed {
    seen: HashSet<*const ()>,
    bytes: usize,
}

fn bytes_of(shape: &dyn Shape) -> usize {
    let held = match shape.as_typed_shape() {
        TypedShape::TriMesh(mesh) => mesh.heap_memory_size(),

        TypedShape::HeightField(ground) => {
            let [heights, cells] = [
                (ground.heights().nrows(), ground.heights().ncols()),
                (ground.nrows(), ground.ncols()),
            ]
            .map(|(rows, columns)| rows * columns);

            heights * size_of::<f64>() + cells * size_of::<HeightFieldCellStatus>()
        }

        TypedShape::ConvexPolyhedron(hull) => {
            size_of_val(hull.points())
                + size_of_val(hull.faces())
                + size_of_val(hull.edges())
                + size_of_val(hull.vertices())
                + size_of_val(hull.vertices_adj_to_face())
                + size_of_val(hull.edges_adj_to_face())
                + size_of_val(hull.faces_adj_to_vertex())
        }

        _ => 0,
    };

    size_of_val(shape) + held
}

impl Weighed {
    fn takes(&mut self, shape: &SharedShape) {
        if self.seen.insert(Arc::as_ptr(&shape.0).cast()) {
            self.bytes += bytes_of(&*shape.0);
        }
    }
}

pub fn bodies_held(world: &World) -> usize {
    world
        .get_resource::<Physics>()
        .map_or(0, |physics| physics.world.bodies.len())
}

pub fn bytes_of_solids(world: &World) -> usize {
    let mut weighed = Weighed::default();

    if let Some(forms) = world.get_resource::<Forms>() {
        for shape in forms.shapes() {
            weighed.takes(shape);
        }
    }

    if let Some(physics) = world.get_resource::<Physics>() {
        weighed.bytes += physics.world.bodies.len() * size_of::<RigidBody>();

        for (_, solid) in physics.world.colliders.iter() {
            weighed.bytes += size_of::<Collider>();
            weighed.takes(solid.shared_shape());
        }
    }

    weighed.bytes
}
