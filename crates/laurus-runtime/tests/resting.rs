use std::time::{Duration, Instant};

use bevy_ecs::{hierarchy::ChildOf, schedule::Schedule, world::World};
use laurus_physics::{Solid, bodies_take_their_places};
use laurus_runtime::Game;
use laurus_scene::{Model, Place, Standing, everything_stands};

const COUNT: usize = 100_000;
const RUNS: u32 = 200;
const A_STEP: Duration = Duration::from_micros(16_667);

fn resting(count: usize) -> impl Iterator<Item = (Place, Standing, Model)> {
    (0..count).map(|number| {
        (
            Place {
                at: [(number % 200) as f64, 0.0, (number / 200) as f64],
                ..Place::default()
            },
            Standing::default(),
            Model {
                file: "square.gltf".to_owned(),
                ..Model::default()
            },
        )
    })
}

fn a_run_of(world: &mut World, schedule: &mut Schedule) -> Duration {
    let begun = Instant::now();

    for _ in 0..RUNS {
        schedule.run(world);
    }

    begun.elapsed() / RUNS
}

fn measure(name: &str, game: &mut Game) {
    let mut stands = Schedule::default();
    let mut takes_places = Schedule::default();

    stands.add_systems(everything_stands);
    takes_places.add_systems(bodies_take_their_places);

    game.advance(A_STEP);
    game.advance(A_STEP);

    for _ in 0..2 {
        stands.run(&mut game.world);
        takes_places.run(&mut game.world);
    }

    let stand = a_run_of(&mut game.world, &mut stands);
    let take = a_run_of(&mut game.world, &mut takes_places);

    println!("{name}: everything_stands {stand:?}, bodies_take_their_places {take:?}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_pass_over_places_that_stand_still() {
    let mut game = Game::default();

    game.world.spawn_batch(resting(COUNT)).count();

    measure("places", &mut game);

    let mut game = Game::default();

    let parents: Vec<_> = game.world.spawn_batch(resting(COUNT / 10)).collect();

    for parent in parents {
        game.world
            .spawn_batch(resting(9).map(|thing| (thing, ChildOf(parent))))
            .count();
    }

    measure("a tenth of them parents of nine", &mut game);

    let mut game = Game::default();

    game.world
        .spawn_batch(
            resting(COUNT)
                .map(|(place, standing, model)| (place, standing, model, Solid::default())),
        )
        .count();

    measure("solids", &mut game);
}
