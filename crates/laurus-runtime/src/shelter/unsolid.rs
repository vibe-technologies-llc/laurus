use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    query::{Changed, Or, With},
    resource::Resource,
    system::{Query, SystemState},
    world::World,
};
use laurus_physics::{Barriers, Blown, Drawn, Forms, Stature, Thicket, Unsolid, Windbreak};
use laurus_scene::{Model, Place, Strewn};

use crate::{driving::standing, sound::barred::is_passed_by};

type Moved = Or<(Changed<Model>, Changed<Place>, Changed<ChildOf>)>;
type Asked = (
    Query<'static, 'static, Entity, Moved>,
    Query<'static, 'static, Entity, With<Model>>,
);

#[derive(Default, Resource)]
pub struct Walls {
    barriers: Barriers,
    known: EntityHashSet,
    asked: Option<SystemState<Asked>>,
    changes: u64,
}

fn models_at_or_below(world: &World, moved: &[Entity]) -> EntityHashSet {
    let mut models = EntityHashSet::default();
    let mut seen = EntityHashSet::default();
    let mut to_see = moved.to_vec();

    while let Some(one) = to_see.pop() {
        if !seen.insert(one) {
            continue;
        }

        if world.get::<Model>(one).is_some() {
            models.insert(one);
        }

        to_see.extend(world.get::<Children>(one).into_iter().flatten());
    }

    models
}

impl Walls {
    pub fn follows(&mut self, world: &mut World) {
        let is = world.resource::<Forms>().changes_of_the_barriers();

        if is == self.changes && self.barriers.is_empty() && self.known.is_empty() {
            return;
        }

        let asked = self.asked.get_or_insert_with(|| SystemState::new(world));
        let (moved, all) = asked.get(world).expect("queries that only read a world");

        let anew = self.changes != is;
        let moved: Vec<Entity> = moved.iter().collect();
        let gone: Vec<Entity> = self
            .known
            .iter()
            .filter(|known| !all.contains(**known))
            .copied()
            .collect();

        let changed = if anew {
            all.iter().collect()
        } else {
            models_at_or_below(world, &moved)
        };

        self.changes = is;

        for gone in gone {
            self.known.remove(&gone);
            self.barriers.goes(gone);
        }

        for of in changed {
            self.known.insert(of);
            self.stands(world, of);
        }

        self.barriers.settles();
    }

    fn stands(&mut self, world: &World, of: Entity) {
        let barrier = world
            .get::<Model>(of)
            .and_then(|model| world.resource::<Forms>().barrier_of(&model.file));

        match barrier {
            Some(barrier) => self.barriers.stands(of, barrier, &standing(world, of)),
            None => self.barriers.goes(of),
        }
    }

    pub fn beside<R>(
        &self,
        world: &World,
        of: Entity,
        grown: &[Windbreak],
        asks: impl FnOnce(Unsolid<'_>) -> R,
    ) -> R {
        let is_felt = is_passed_by(world, &self.barriers, Some(of));

        asks(Unsolid {
            drawn: Some(Drawn {
                barriers: &self.barriers,
                is_felt: &is_felt,
            }),
            grown,
            itself: is_a_blown_body(world, of).then_some(of),
        })
    }
}

fn is_a_blown_body(world: &World, of: Entity) -> bool {
    world.get::<Blown>(of).is_some()
}

pub fn all_that_grows(world: &mut World) -> Vec<Windbreak> {
    let mut strewn = world.query::<(Entity, &Thicket, &Stature, &Strewn)>();
    let world = &*world;
    let mut grown: Vec<(Entity, Windbreak)> = strewn
        .iter(world)
        .filter_map(|(entity, thicket, stature, strewn)| {
            let stands = match strewn.box_about(&standing(world, entity)) {
                Some((bottom, _)) => bottom,
                None => standing(world, world.get::<ChildOf>(entity)?.parent()),
            };

            Some((entity, Windbreak::of(thicket, stature, strewn, stands)?))
        })
        .collect();

    grown.sort_unstable_by_key(|(entity, _)| *entity);
    grown.into_iter().map(|(_, windbreak)| windbreak).collect()
}
