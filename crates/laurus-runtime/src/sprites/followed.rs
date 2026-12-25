use std::iter;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    query::{ArchetypeFilter, With, Without},
    system::{Query, SystemState},
    world::{Ref, World as Entities, WorldId},
};
use laurus_physics::Breaks;
use laurus_scene::{Rows, Standing};

use crate::hidden::OutOfSight;

type Asked<P, F> = (
    Query<
        'static,
        'static,
        (Entity, Ref<'static, P>, Ref<'static, Standing>),
        (Without<OutOfSight>, F),
    >,
    Query<'static, 'static, Entity, (With<P>, With<Standing>, Without<OutOfSight>, F)>,
);

pub struct Followed<P: Component, F: ArchetypeFilter + 'static = ()> {
    of: WorldId,
    asked: SystemState<Asked<P, F>>,
    known: EntityHashSet,
    is_new: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Turned {
    pub changed: Vec<Entity>,
    pub gone: Vec<Entity>,
    pub looked_at: usize,
}

impl<P: Component, F: ArchetypeFilter + 'static> Followed<P, F> {
    pub fn new(entities: &mut Entities) -> Self {
        Self {
            of: entities.id(),
            asked: SystemState::new(entities),
            known: EntityHashSet::default(),
            is_new: true,
        }
    }

    pub fn is_of(&self, entities: &Entities) -> bool {
        self.of == entities.id()
    }

    pub fn follow(&mut self, entities: &mut Entities, anew: bool) -> Turned {
        let anew = anew || self.is_new;

        self.is_new = false;

        let (parts, all) = self
            .asked
            .get(entities)
            .expect("queries that only read a world");
        let mut turned = Turned::default();

        for (rows, parts, standing) in parts.contiguous_iter().expect("parts stand in tables") {
            let (_, are_changed) = Rows::changed_among(parts);
            let (_, have_moved) = Rows::changed_among(standing);

            let changed = [are_changed, have_moved];

            if !anew && changed.iter().all(Option::is_none) {
                continue;
            }

            turned.looked_at += rows.len();
            turned.changed.extend(
                rows.iter()
                    .enumerate()
                    .filter(|(row, _)| {
                        anew || changed.iter().flatten().any(|rows| rows.is_changed(*row))
                    })
                    .map(|(_, entity)| *entity),
            );
        }

        self.known.extend(turned.changed.iter().copied());

        if self.known.len() != all.iter().len() {
            turned.looked_at += self.known.len();
            turned.gone = self
                .known
                .iter()
                .filter(|entity| !all.contains(**entity))
                .copied()
                .collect();

            for gone in &turned.gone {
                self.known.remove(gone);
            }
        }

        turned
    }
}

pub struct FollowedAsItBreaks<P: Component> {
    parts: Followed<P>,
    breaks: Followed<Breaks, With<P>>,
}

impl<P: Component> FollowedAsItBreaks<P> {
    pub fn new(entities: &mut Entities) -> Self {
        Self {
            parts: Followed::new(entities),
            breaks: Followed::new(entities),
        }
    }

    pub fn is_of(&self, entities: &Entities) -> bool {
        self.parts.is_of(entities)
    }

    pub fn follow(&mut self, entities: &mut Entities) -> Turned {
        let mut parts = self.parts.follow(entities, false);
        let breaks = self.breaks.follow(entities, false);

        parts.changed.extend(
            iter::chain(breaks.changed, breaks.gone)
                .filter(|entity| entities.get::<P>(*entity).is_some()),
        );

        parts
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use bevy_ecs::{change_detection::DetectChangesMut, entity::Entity, world::World as Entities};
    use laurus_scene::{Sprite, Standing};

    use super::{Followed, Turned};
    use crate::{Game, hidden::OutOfSight};

    const MANY: usize = 10_000;
    const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
    const RUNS: u32 = 200;

    fn many_sprites(game: &mut Game) -> Vec<Entity> {
        game.world
            .spawn_batch((0..MANY).map(|_| {
                (
                    Standing::default(),
                    Sprite {
                        picture: "figure.png".to_owned(),
                        ..Sprite::default()
                    },
                )
            }))
            .collect()
    }

    fn frame_of(entities: &mut Entities, sprite: Entity, frame: u32) {
        entities.get_mut::<Sprite>(sprite).expect("a sprite").frame = frame;
    }

    #[test]
    fn a_frame_with_nothing_changed_stands_no_sprite_and_a_changed_one_is_stood() {
        let mut game = Game::default();

        let all = many_sprites(&mut game);
        let mut followed = Followed::<Sprite>::new(&mut game.world);

        let mut after_a_frame = |game: &mut Game, change: &dyn Fn(&mut Entities)| {
            change(&mut game.world);
            game.advance(A_FRAME);

            followed.follow(&mut game.world, false)
        };

        let first = after_a_frame(&mut game, &|_| {});
        let at_rest = after_a_frame(&mut game, &|_| {});
        let as_one_turns = after_a_frame(&mut game, &|entities| frame_of(entities, all[7], 3));
        let as_two_go = after_a_frame(&mut game, &|entities| {
            entities.entity_mut(all[8]).insert(OutOfSight::default());
            entities.despawn(all[9]);
        });
        let as_one_comes_back = after_a_frame(&mut game, &|entities| {
            entities.entity_mut(all[8]).remove::<OutOfSight>();
            entities
                .get_mut::<Standing>(all[8])
                .expect("a standing")
                .set_changed();
        });
        let anew = followed.follow(&mut game.world, true);

        assert_eq!(first.changed.len(), MANY);
        assert_eq!(at_rest, Turned::default());
        assert_eq!(as_one_turns.changed, [all[7]]);
        assert!(as_one_turns.gone.is_empty());
        assert!(as_two_go.changed.is_empty());
        assert_eq!(as_two_go.gone.len(), 2);
        assert!(as_two_go.gone.contains(&all[8]) && as_two_go.gone.contains(&all[9]));
        assert_eq!(as_one_comes_back.changed, [all[8]]);
        assert!(as_one_comes_back.gone.is_empty());
        assert_eq!(anew.changed.len(), MANY - 1);
    }

    #[test]
    #[ignore = "it measures and proves nothing"]
    fn what_it_costs_to_follow_ten_thousand_sprites_that_stand_still() {
        let mut game = Game::default();

        many_sprites(&mut game);

        let mut followed = Followed::<Sprite>::new(&mut game.world);

        followed.follow(&mut game.world, false);
        game.advance(A_FRAME);

        let begun = Instant::now();

        for _ in 0..RUNS {
            followed.follow(&mut game.world, false);
        }

        let at_rest = begun.elapsed() / RUNS;
        let begun = Instant::now();

        for _ in 0..RUNS {
            followed.follow(&mut game.world, true);
        }

        println!(
            "{MANY} sprites: {at_rest:?} at rest, {:?} walked whole",
            begun.elapsed() / RUNS
        );
    }
}
