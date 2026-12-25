use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use bevy_ecs::{change_detection::DetectChanges, entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DVec2, DVec3, Vec3};
use laurus_scene::{
    Figure, Flat, FlatShape, Model, Parallax, Place, Sprite, Standing, View, Whole,
};

use super::{Again, Layers, MOST_TIMES_AGAIN, layers_come_back, layers_go_by};
use crate::{
    Game,
    sprites::{Followed, Seen},
};

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const HALF_A_VIEW: DVec2 = DVec2::new(8.0, 4.5);
const A_METRE_ACROSS: [Vec3; 2] = [Vec3::new(-0.5, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.0)];

fn flat() -> Game {
    let mut game = Game::default();

    game.world.spawn((Whole, Flat::default()));

    game
}

fn standing_at(world: &mut World, at: [f64; 3]) -> Entity {
    world
        .spawn((
            Place {
                at,
                ..Place::default()
            },
            Standing::default(),
        ))
        .id()
}

fn seen_from(from: DVec2) -> Vec<Seen> {
    vec![Seen {
        middle: from,
        half: HALF_A_VIEW,
    }]
}

fn seen_through(world: &mut World, from: DVec2) -> bool {
    layers_go_by(world, from, seen_from(from))
}

fn at(world: &World, entity: Entity) -> DVec3 {
    world.get::<Standing>(entity).expect("a standing").at
}

fn all_again(world: &World, entity: Entity) -> Vec<(u32, DVec3)> {
    let standing = world.get::<Standing>(entity).expect("a standing");

    world
        .resource::<Layers>()
        .again(entity, standing, || Some(A_METRE_ACROSS), 0.0)
        .map(|again| (again.number, again.of(standing).at))
        .collect()
}

#[test]
fn a_layer_goes_by_at_its_own_share_of_the_way_with_all_that_hangs_from_it() {
    let mut game = flat();

    let world = &mut game.world;

    let hills = standing_at(world, [3.0, 1.0, -5.0]);
    let tree = standing_at(world, [1.0, 0.0, 0.1]);
    let cloud = standing_at(world, [0.0, 4.0, 0.0]);
    let eye = standing_at(world, [0.0, 0.0, 0.0]);
    let street = standing_at(world, [7.0, 0.0, 0.0]);

    world.entity_mut(hills).insert(Parallax {
        across: 0.25,
        up: 0.5,
        from_across: 2.0,
        ..Parallax::default()
    });
    world.entity_mut(tree).insert(ChildOf(hills));
    world.entity_mut(cloud).insert((
        ChildOf(hills),
        Parallax {
            across: 0.0,
            up: 1.0,
            ..Parallax::default()
        },
    ));
    world
        .entity_mut(eye)
        .insert((ChildOf(hills), View::default()));

    game.advance(A_FRAME);

    let goes_by = seen_through(&mut game.world, DVec2::new(10.0, 6.0));

    assert!(goes_by);
    assert_eq!(at(&game.world, hills), DVec3::new(9.0, 4.0, -5.0));
    assert_eq!(at(&game.world, tree), DVec3::new(10.0, 4.0, -4.9));
    assert_eq!(at(&game.world, cloud), DVec3::new(13.0, 5.0, -5.0));
    assert_eq!(at(&game.world, eye), DVec3::new(3.0, 1.0, -5.0));
    assert_eq!(at(&game.world, street), DVec3::new(7.0, 0.0, 0.0));

    assert!(!seen_through(&mut game.world, DVec2::new(10.0, 6.0)));
}

#[test]
fn a_layer_stands_where_it_is_written_whenever_the_world_goes_on() {
    let mut game = flat();

    let hills = standing_at(&mut game.world, [3.0, 1.0, -5.0]);

    game.world.entity_mut(hills).insert(Parallax::default());
    game.advance(A_FRAME);

    for across in [4.0, 90.0, -30.0] {
        seen_through(&mut game.world, DVec2::new(across, 0.0));

        assert_eq!(at(&game.world, hills).x, 3.0 + across * 0.5);

        game.advance(A_FRAME);

        assert_eq!(at(&game.world, hills), DVec3::new(3.0, 1.0, -5.0));
    }

    seen_through(&mut game.world, DVec2::new(4.0, 0.0));
    game.world.get_mut::<Place>(hills).expect("a place").at[0] = 8.0;
    game.advance(A_FRAME);

    assert_eq!(at(&game.world, hills).x, 8.0);

    seen_through(&mut game.world, DVec2::new(4.0, 0.0));

    assert_eq!(at(&game.world, hills).x, 10.0);
}

#[test]
fn nothing_goes_by_in_a_scene_that_is_not_flat() {
    let mut game = Game::default();

    let hills = standing_at(&mut game.world, [3.0, 1.0, -5.0]);

    game.world.entity_mut(hills).insert(Parallax::default());
    game.advance(A_FRAME);

    assert!(!seen_through(&mut game.world, DVec2::new(10.0, 6.0)));
    assert_eq!(at(&game.world, hills), DVec3::new(3.0, 1.0, -5.0));
}

#[test]
fn only_what_goes_by_otherwise_is_followed_anew_and_what_is_no_layer_any_more_comes_back() {
    let mut game = flat();

    let hills = standing_at(&mut game.world, [3.0, 1.0, -5.0]);
    let mut followed = Followed::<Sprite>::new(&mut game.world);

    game.world
        .entity_mut(hills)
        .insert((Parallax::default(), Sprite::default()));

    let mut after_a_frame = |game: &mut Game, across: f64| {
        game.advance(A_FRAME);
        seen_through(&mut game.world, DVec2::new(across, 0.0));

        followed.follow(&mut game.world, false).changed
    };

    let first = after_a_frame(&mut game, 2.0);
    let at_rest = after_a_frame(&mut game, 2.0);
    let as_it_goes_by = after_a_frame(&mut game, 2.5);

    game.world.entity_mut(hills).remove::<Parallax>();

    let as_no_layer = after_a_frame(&mut game, 2.5);
    let ever_after = after_a_frame(&mut game, 3.0);

    assert_eq!(first, [hills]);
    assert!(at_rest.is_empty());
    assert_eq!(as_it_goes_by, [hills]);
    assert_eq!(as_no_layer, [hills]);
    assert!(ever_after.is_empty());
    assert_eq!(at(&game.world, hills), DVec3::new(3.0, 1.0, -5.0));
}

#[test]
fn a_figure_in_a_layer_is_shown_moved_with_its_change_seen_and_read_where_written() {
    let mut game = flat();

    let puppet = standing_at(&mut game.world, [1.0, 2.0, 0.0]);

    game.world.entity_mut(puppet).insert((
        Figure::default(),
        Model::default(),
        Parallax {
            across: 0.5,
            up: 1.0,
            ..Parallax::default()
        },
    ));
    game.advance(A_FRAME);
    seen_through(&mut game.world, DVec2::new(4.0, 0.0));
    game.world.clear_trackers();

    assert_eq!(at(&game.world, puppet), DVec3::new(3.0, 2.0, 0.0));

    seen_through(&mut game.world, DVec2::new(6.0, 0.0));

    let is_told = game
        .world
        .entity(puppet)
        .get_ref::<Standing>()
        .expect("a standing")
        .is_changed();

    assert!(is_told);
    assert_eq!(at(&game.world, puppet), DVec3::new(4.0, 2.0, 0.0));

    layers_come_back(&mut game.world);

    assert_eq!(at(&game.world, puppet), DVec3::new(1.0, 2.0, 0.0));
}

#[test]
fn what_leaps_to_another_of_its_times_is_told_and_what_only_goes_by_is_not() {
    let mut game = flat();

    let fence = standing_at(&mut game.world, [1.0, 0.0, -5.0]);

    game.world.entity_mut(fence).insert(Parallax {
        across: 0.5,
        up: 1.0,
        again_across: 5.0,
        ..Parallax::default()
    });
    game.advance(A_FRAME);

    let leapt_at = [0.0, 1.0, 2.0, 7.0].map(|across| {
        seen_through(&mut game.world, DVec2::new(across, 0.0));
        game.world.resource_mut::<Layers>().come_round()
    });

    assert_eq!(leapt_at, [vec![], vec![], vec![], vec![fence]]);
}

#[test]
fn a_layer_comes_again_from_edge_to_edge_wherever_it_is_seen_from_and_none_of_it_leaps() {
    const APART: f64 = 5.0;
    const A_STEP: f64 = 0.25;

    let mut game = flat();

    let fence = standing_at(&mut game.world, [1.0, 0.0, -5.0]);

    game.world.entity_mut(fence).insert(Parallax {
        across: 0.3,
        up: 1.0,
        again_across: APART,
        ..Parallax::default()
    });
    game.advance(A_FRAME);

    for begins in [0.0, -70.0, 1e6] {
        let mut before: BTreeMap<u32, DVec3> = BTreeMap::new();

        for step in 0..400 {
            let from = DVec2::new(begins + f64::from(step) * A_STEP, 0.0);

            seen_through(&mut game.world, from);

            let again: BTreeMap<u32, DVec3> = all_again(&game.world, fence).into_iter().collect();
            let mut across: Vec<f64> = again.values().map(|at| at.x - from.x).collect();

            across.sort_by(f64::total_cmp);

            assert!((3..=4).contains(&across.len()), "{across:?}");
            assert!(across[0] - 0.5 - APART < -HALF_A_VIEW.x, "{across:?}");
            assert!(across[across.len() - 1] + 0.5 + APART > HALF_A_VIEW.x);
            assert!(
                across
                    .windows(2)
                    .all(|two| (two[1] - two[0] - APART).abs() < 1e-6)
            );

            for (number, at) in &again {
                if let Some(before) = before.get(number) {
                    assert!(
                        (at.x - before.x - A_STEP * 0.7).abs() < 1e-6,
                        "{step} {number}"
                    );
                }
            }

            before = again;
            game.advance(A_FRAME);
        }
    }
}

#[test]
fn a_layer_that_comes_again_every_hair_is_shown_only_so_many_times() {
    let mut game = flat();

    let fence = standing_at(&mut game.world, [1.0, 0.0, -5.0]);

    game.world.entity_mut(fence).insert((
        FlatShape::default(),
        Parallax {
            again_across: 2e-3,
            again_up: 2e-3,
            ..Parallax::default()
        },
    ));
    game.advance(A_FRAME);
    seen_through(&mut game.world, DVec2::new(3.0, 0.0));

    let many = all_again(&game.world, fence).len() as i64;

    assert!(many > MOST_TIMES_AGAIN);
    assert!(many <= (MOST_TIMES_AGAIN + 2).pow(2), "{many}");
}

#[test]
fn what_is_in_no_layer_or_seen_by_nobody_stands_once() {
    let mut game = flat();

    let fence = standing_at(&mut game.world, [1.0, 0.0, -5.0]);
    let street = standing_at(&mut game.world, [2.0, 0.0, 0.0]);

    game.world.entity_mut(fence).insert(Parallax {
        again_across: 1.0,
        ..Parallax::default()
    });
    game.advance(A_FRAME);
    layers_go_by(&mut game.world, DVec2::ZERO, Vec::new());

    assert_eq!(all_again(&game.world, fence).len(), 1);

    seen_through(&mut game.world, DVec2::ZERO);

    let street_again: Vec<Again> = game
        .world
        .resource::<Layers>()
        .again(street, &Standing::default(), || None, 0.0)
        .collect();

    assert!(all_again(&game.world, fence).len() > 10);
    assert_eq!(street_again, [Again::default()]);

    layers_come_back(&mut game.world);

    assert_eq!(all_again(&game.world, fence).len(), 1);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_that_a_thousand_things_go_by() {
    const MANY: usize = 1000;
    const RUNS: u32 = 400;

    let mut game = flat();

    let hills = standing_at(&mut game.world, [3.0, 1.0, -5.0]);

    game.world.entity_mut(hills).insert(Parallax::default());

    for number in 0..MANY {
        let tree = standing_at(&mut game.world, [number as f64, 0.0, 0.1]);

        game.world
            .entity_mut(tree)
            .insert((ChildOf(hills), Sprite::default()));
    }

    game.advance(A_FRAME);

    for (said, a_frame) in [("as the view stands", 0.0), ("as it goes", 0.1)] {
        let mut least = Duration::MAX;

        for run in 0..RUNS {
            let begun = Instant::now();

            seen_through(
                &mut game.world,
                DVec2::new(f64::from(run) * a_frame + 1.0, 0.0),
            );
            layers_come_back(&mut game.world);
            least = least.min(begun.elapsed());
        }

        println!("{MANY} things in a layer, {said}: {least:?} a frame");
    }
}
