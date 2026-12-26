use std::{collections::BTreeSet, path::Path};

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    schedule::{IntoScheduleConfigs, Schedule},
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_physics::Physics;
use laurus_render::{ItsOwn, Met, Plumb, Plumbs, Sounded};
use laurus_scene::{Id, Known, Place, Scene, everything_stands};

use crate::{
    blocks::blocks_take_shape,
    error::Result,
    game::Game,
    project::Opened,
    roots::Roots,
    stage::{Folders, with_all_below},
    systems::Tells as _,
    undrawn::Undrawn,
};

const A_HAIR: f64 = 1.0e-3;

pub struct SolidAsWritten {
    game: Game,
    undrawn: Undrawn,
    physics: Physics,
}

fn stands(world: &mut World) {
    let mut stands = Schedule::default();

    stands.add_systems((everything_stands.told(), blocks_take_shape.told()).chain());
    stands.run(world);
}

fn upward_of_the_line(facing: Vec3, toward: Vec3) -> Vec3 {
    if facing.dot(toward) > 0.0 {
        -facing
    } else {
        facing
    }
}

impl SolidAsWritten {
    pub fn of(path: &Path, scene: &Scene, folders: &Folders) -> Result<Self> {
        let project = Opened::around(path);
        let roots = Roots::of(path, project.as_ref(), &folders.sources);

        let mut game = Game::default();
        let mut undrawn = Undrawn::within(&roots, folders.library.clone());

        undrawn.brings_what_is_written(scene, &mut game.world)?;
        game.fill(scene)?;

        let mut solid = Self {
            game,
            undrawn,
            physics: Physics::default(),
        };

        solid.stands_anew();

        Ok(solid)
    }

    fn stands_anew(&mut self) {
        let world = &mut self.game.world;

        self.undrawn.follow(world);
        stands(world);
        self.undrawn.follow(world);
        self.physics = Physics::of_all_that_is_solid_in(world).unwrap_or_default();
    }

    pub fn moves<'a>(&mut self, places: impl IntoIterator<Item = (&'a Id, Place)>) {
        for (id, place) in places {
            if let Some(entity) = self.game.world.resource::<Known>().entity(id) {
                self.game.world.entity_mut(entity).insert(place);
            }
        }

        self.stands_anew();
    }

    pub fn things_with_all_below<'a>(&self, ids: impl IntoIterator<Item = &'a Id>) -> Vec<u32> {
        with_all_below(&self.game.world, ids)
            .into_iter()
            .map(Entity::index_u32)
            .collect()
    }

    pub fn corners_of_what_is_solid<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a Id>,
    ) -> Vec<DVec3> {
        let things: EntityHashSet = with_all_below(&self.game.world, ids).into_iter().collect();

        self.physics
            .bounds_of_the_solids_of(&things)
            .into_iter()
            .flat_map(|[least, most]| {
                (0..8).map(move |corner| {
                    let of = |axis: u32, low: f64, high: f64| {
                        if corner & (1 << axis) == 0 { low } else { high }
                    };

                    DVec3::new(
                        of(0, least.x, most.x),
                        of(1, least.y, most.y),
                        of(2, least.z, most.z),
                    )
                })
            })
            .collect()
    }

    pub fn sounds(&self, plumbs: &Plumbs) -> Sounded {
        let own: Vec<BTreeSet<u32>> = plumbs
            .things
            .iter()
            .map(|things| things.iter().copied().collect())
            .collect();
        let none = BTreeSet::new();

        Sounded {
            number: plumbs.number,
            met: plumbs
                .lines
                .iter()
                .map(|line| self.met_by(line, own.get(line.passes).unwrap_or(&none)))
                .collect(),
        }
    }

    fn met_by(&self, line: &Plumb, own: &BTreeSet<u32>) -> Met {
        let is_its_own = |entity: Entity| own.contains(&entity.index_u32());
        let mut beneath = 0.0;
        let mut climbs = f64::from(line.climbs);

        if let Some(ItsOwn { from, toward, high }) = line.itself.filter(|itself| itself.high > 0.0)
        {
            let high = f64::from(high);
            let Some(under) = self
                .physics
                .first_crossed_into(from, toward, high, is_its_own)
            else {
                return Met::IsNotThere;
            };

            let end = from + toward.as_dvec3() * high;
            let thick = self
                .physics
                .first_crossed_into(end, -toward, high, is_its_own)
                .map_or(0.0, |over| high - over.distance - under.distance);

            beneath = under.distance;
            climbs = climbs.max((thick * 0.5).max(A_HAIR));
        }

        let from = line.from - line.toward.as_dvec3() * (beneath + climbs);
        let farthest = climbs + f64::from(line.farthest);

        self.physics
            .first_crossed_into(from, line.toward, farthest, |entity| !is_its_own(entity))
            .map_or(Met::Nothing, |below| Met::Something {
                thing: below.entity.index_u32(),
                gap: (below.distance - climbs) as f32,
                facing: upward_of_the_line(below.facing, line.toward),
                part: None,
            })
    }
}
