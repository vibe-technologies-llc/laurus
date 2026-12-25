use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DVec2, Vec2, Vec3};
use laurus_physics::Solid;
use laurus_scene::{FlatShape, Id, Known, Lattice, Place, Tilemap, Tiles, truly_standing};

use super::Pans;

const METRES_A_STEP_AN_EDGE_CREEPS: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub least: [Option<f64>; 2],
    pub most: [Option<f64>; 2],
}

fn box_in_its_own_place(world: &World, entity: Entity) -> Option<[Vec2; 2]> {
    if let Some(tilemap) = world.get::<Tilemap>(entity) {
        let tiles = Tiles::of(tilemap).ok()?;
        let bounds = Lattice::of(tilemap).bounds([tiles.wide(), tiles.high()]);

        return Some(bounds.map(|corner| corner.as_vec2() * tilemap.metres));
    }

    if let Some(shape) = world.get::<FlatShape>(entity) {
        return shape.cut().ok()?.bounds();
    }

    let [wide, high, _] = world.get::<Solid>(entity)?.size;

    let half = DVec2::new(wide, high).as_vec2() * 0.5;

    Some([-half, half])
}

fn box_of(world: &World, entity: Entity) -> Option<[DVec2; 2]> {
    let [least, most] = box_in_its_own_place(world, entity)?;
    let standing = truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    );

    let corners = [
        [least.x, least.y],
        [most.x, least.y],
        [most.x, most.y],
        [least.x, most.y],
    ]
    .map(|[x, y]| standing.point(Vec3::new(x, y, 0.0)).truncate());

    Some([
        corners.into_iter().fold(DVec2::INFINITY, DVec2::min),
        corners.into_iter().fold(DVec2::NEG_INFINITY, DVec2::max),
    ])
}

fn kept_between(least: Option<f64>, most: Option<f64>, (at, half): (f64, f64)) -> f64 {
    match (
        least.map(|least| least + half),
        most.map(|most| most - half),
    ) {
        (Some(least), Some(most)) if least > most => f64::midpoint(least, most),
        (Some(least), Some(most)) => at.clamp(least, most),
        (Some(least), None) => at.max(least),
        (None, Some(most)) => at.min(most),
        (None, None) => at,
    }
}

impl Edges {
    pub fn of(world: &World, eyes: Entity, pans: &Pans) -> Self {
        let of_the_box = Id::new(&pans.within)
            .and_then(|within| {
                world
                    .resource::<Known>()
                    .found_from(world.get::<Id>(eyes), &within)
            })
            .and_then(|within| box_of(world, within));
        let [least, most] = of_the_box.map_or([[None; 2]; 2], |corners| {
            corners.map(|corner| corner.to_array().map(Some))
        });

        Self {
            least: [pans.left.or(least[0]), pans.bottom.or(least[1])],
            most: [pans.right.or(most[0]), pans.top.or(most[1])],
        }
    }

    pub fn keeps(&self, middle: DVec2, half: DVec2) -> DVec2 {
        DVec2::new(
            kept_between(self.least[0], self.most[0], (middle.x, half.x)),
            kept_between(self.least[1], self.most[1], (middle.y, half.y)),
        )
    }

    pub fn leap_from(&self, before: &Self) -> bool {
        let sides = |edges: &Self| {
            let ([left, bottom], [right, top]) = (edges.least, edges.most);

            [left, bottom, right, top]
        };

        sides(self)
            .into_iter()
            .zip(sides(before))
            .any(|(now, before)| match (now, before) {
                (Some(now), Some(before)) => (now - before).abs() > METRES_A_STEP_AN_EDGE_CREEPS,
                (now, before) => now.is_some() != before.is_some(),
            })
    }
}
