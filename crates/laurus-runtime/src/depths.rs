use bevy_ecs::{entity::Entity, query::Without, world::World};
use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_core::sea::{
    SeaNow,
    surf::{Ashore, Over},
};
use laurus_physics::{Basin, Basins, Fluid, Plane, Rivers, Shores, face_of_a_pond_over};
use laurus_render::Fog;
use laurus_scene::{Clock, River, Standing, Tide, Water};

use crate::{
    hidden::OutOfSight,
    meanings::as_meant,
    regions::Afar,
    rivers,
    water::{Filled, Sounded, filled, half_of, lies_in, sea_at},
};

#[derive(Default)]
pub struct Depths {
    sea: Option<(SeaNow, f64)>,
    open: Vec<Sheet>,
    in_rooms: Vec<Sheet>,
    rooms: Vec<Entity>,
    rivers: Vec<(Entity, Filled)>,
    ponds: Vec<Entity>,
}

#[derive(Clone, Copy)]
enum Moment {
    Shown,
    Stepped,
}

struct Sheet {
    from_the_sheet: Mat3,
    at: DVec3,
    half: Vec3,
    bottom: f64,
    filled: Filled,
    shore: Option<Sounded>,
}

#[derive(Clone, Copy)]
struct Sought {
    at: DVec3,
    from: DVec3,
}

struct Covered {
    face: f64,
    filled: Filled,
}

impl Sheet {
    fn of(water: &Water, standing: &Standing, bottom: f64, shore: Option<Sounded>) -> Self {
        Self {
            from_the_sheet: standing.turned.inverse(),
            at: standing.at,
            half: half_of(water),
            bottom,
            filled: filled(water),
            shore,
        }
    }

    fn risen_at(&self, sea: &SeaNow, at: DVec3) -> f64 {
        let over = Over {
            strength: f64::from(self.filled.ripples),
            ashore: self.shore.as_ref().map(|sounded| Ashore {
                shore: sounded.shoals(),
                middle: DVec2::new(self.at.x, self.at.z),
            }),
        };

        sea.lifted(DVec2::new(at.x, at.z), 0.0, &over).height
    }

    fn covers(&self, sea: Option<&(SeaNow, f64)>, Sought { at, from }: Sought) -> Option<Covered> {
        let within = self.from_the_sheet * (from - self.at).as_vec3();
        let waves = sea.filter(|_| self.filled.ripples > 0.0);
        let highest = waves.map_or(0.0, |(_, highest)| highest * f64::from(self.filled.ripples));

        let is_out_of_it = at.y < self.bottom
            || within.x.abs() > self.half.x
            || within.z.abs() > self.half.z
            || f64::from(within.y) >= highest;

        if is_out_of_it {
            return None;
        }

        let risen = waves.map_or(0.0, |(sea, _)| self.risen_at(sea, at));

        (f64::from(within.y) < risen).then_some(Covered {
            face: self.at.y + risen,
            filled: self.filled,
        })
    }
}

impl Depths {
    pub fn of(world: &mut World) -> Self {
        Self::at(world, Moment::Shown)
    }

    pub fn of_the_step(world: &mut World) -> Self {
        Self::at(world, Moment::Stepped)
    }

    fn at(world: &mut World, moment: Moment) -> Self {
        let ponds = ponds_of_a_plane_seen_from_the_side(world);
        let tide = *world.resource::<Tide>();
        let (sea_time, share_of_a_step) = match moment {
            Moment::Shown => (tide.shown, world.resource::<Clock>().share_of_a_step),
            Moment::Stepped => (tide.stepped, 1.0),
        };

        let mut waters = world.query_filtered::<(Entity, &Water, &Standing), Without<OutOfSight>>();
        let mut basins = world.query_filtered::<(Entity, &Basin), Without<OutOfSight>>();
        let mut rivers = world.query_filtered::<(Entity, &River), Without<OutOfSight>>();

        let shores = world.get_resource::<Shores>();
        let open: Vec<Sheet> = waters
            .iter(world)
            .map(|(entity, water, standing)| {
                let shore = shores.and_then(|shores| Sounded::of(entity, shores));

                let water = as_meant(world, entity, water);

                Sheet::of(&water, standing, f64::NEG_INFINITY, shore)
            })
            .collect();

        let mut rivers: Vec<(Entity, Filled)> = rivers
            .iter(world)
            .map(|(entity, river)| (entity, rivers::filled(&as_meant(world, entity, river))))
            .collect();

        rivers.sort_unstable_by_key(|(entity, _)| *entity);

        let rooms: Vec<Entity> = basins.iter(world).map(|(entity, _)| entity).collect();

        let in_rooms: Vec<Sheet> = basins
            .iter(world)
            .filter_map(|(entity, basin)| {
                let room = world.get_resource::<Basins>()?.of(entity)?;
                let standing = room.standing(share_of_a_step);

                (!room.is_dry()).then(|| {
                    Sheet::of(
                        &lies_in(&as_meant(world, entity, basin), room),
                        &standing,
                        room.bottom(),
                        None,
                    )
                })
            })
            .collect();

        let is_ruffled = open
            .iter()
            .chain(&in_rooms)
            .any(|sheet| sheet.filled.ripples > 0.0);
        let sea = is_ruffled
            .then(|| sea_at(world, sea_time))
            .flatten()
            .map(|sea| (sea.highest_at_a_shore(), sea))
            .map(|(highest, sea)| (sea, highest));

        Self {
            sea,
            open,
            in_rooms,
            rooms,
            rivers,
            ponds,
        }
    }

    pub const fn are_none(&self) -> bool {
        self.open.is_empty()
            && self.in_rooms.is_empty()
            && self.rivers.is_empty()
            && self.ponds.is_empty()
    }

    fn covers(&self, world: &World, sought: Sought) -> Option<Covered> {
        if self.are_none() {
            return None;
        }

        let sea = self.sea.as_ref();
        let in_a_room = self
            .in_rooms
            .iter()
            .filter_map(|sheet| sheet.covers(sea, sought))
            .max_by(|one, other| one.face.total_cmp(&other.face));

        in_a_room.or_else(|| {
            self.open
                .iter()
                .find_map(|sheet| sheet.covers(sea, sought))
                .or_else(|| self.a_river_covers(world, sought))
                .filter(|_| !self.is_kept_dry(world, sought.at))
        })
    }

    fn a_river_covers(&self, world: &World, Sought { at, from }: Sought) -> Option<Covered> {
        let laid = world.get_resource::<Rivers>()?;

        self.rivers.iter().find_map(|(river, filled)| {
            let course = laid.of(*river)?;
            let face = course.at(DVec2::new(at.x, at.z))?.height;

            (from.y < face && at.y >= face - course.deep).then_some(Covered {
                face,
                filled: *filled,
            })
        })
    }

    fn is_kept_dry(&self, world: &World, at: DVec3) -> bool {
        world.get_resource::<Basins>().is_some_and(|basins| {
            self.rooms
                .iter()
                .filter_map(|room| basins.of(*room))
                .any(|room| room.keeps_dry(at))
        })
    }

    pub fn murk_seen_from(&self, world: &World, eye: DVec3) -> Option<Fog> {
        self.covers(world, Sought { at: eye, from: eye })
            .map(|covered| covered.filled.murk(covered.face))
    }

    pub fn face_over(&self, world: &World, at: DVec3) -> Option<f64> {
        self.face_no_lower_than(world, at, 0.0)
    }

    pub fn face_no_lower_than(&self, world: &World, at: DVec3, metres_below: f64) -> Option<f64> {
        let from = at - DVec3::Y * metres_below;

        self.covers(world, Sought { at, from })
            .map(|covered| covered.face)
            .or_else(|| self.a_pond_covers(world, Sought { at, from }))
    }

    fn a_pond_covers(&self, world: &World, Sought { at, from }: Sought) -> Option<f64> {
        self.ponds
            .iter()
            .filter_map(|pond| face_of_a_pond_over(world, *pond, at))
            .filter(|face| from.y < *face)
            .max_by(f64::total_cmp)
    }
}

fn ponds_of_a_plane_seen_from_the_side(world: &mut World) -> Vec<Entity> {
    if Plane::of_the_world(world).is_none_or(Plane::is_seen_from_above) {
        return Vec::new();
    }

    world
        .query_filtered::<(Entity, &Fluid), Without<Afar>>()
        .iter(world)
        .filter(|(_, fluid)| fluid.is_water())
        .map(|(entity, _)| entity)
        .collect()
}

#[cfg(test)]
mod tests;
