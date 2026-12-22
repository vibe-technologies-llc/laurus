use std::f32::consts::TAU;

use bevy_ecs::{
    component::Component,
    system::{Query, Res},
};
use glam::Vec3;
use laurus_physics::{Body, Solid, Walker, Walking};
use laurus_scene::{Clock, Id, Lamp, Model, Place, Scene, Written};

use super::{
    middle::Weather,
    played::{Played, someone},
};
use crate::{
    game::{Fixed, Game},
    net::Net,
};

const STALLS: u32 = 120;
const FOLK: u32 = 24;
const CRATES: u32 = 12;
const SECONDS_OF_A_ROUND: f32 = 7.0;
const FRAMES_LOOKED_AT: usize = 240;
const FIRST_TOLD_AS_TEXT: usize = 26_215;
const TOLD_A_SECOND_AS_TEXT: usize = 121_059;

#[derive(Component)]
struct Ambles(f32);

fn folk_amble(clock: Res<'_, Clock>, mut folk: Query<'_, '_, (&Ambles, &mut Walking)>) {
    let seconds = clock.steps as f32 / 60.0;

    for (Ambles(phase), mut walking) in &mut folk {
        let way = (seconds / SECONDS_OF_A_ROUND + phase) * TAU;

        walking.wanted = Vec3::new(way.cos(), 0.0, way.sin()) * 1.4;
    }
}

fn at(x: f64, y: f64, z: f64) -> Place {
    Place {
        at: [x, y, z],
        ..Place::default()
    }
}

fn market(spread: f64) -> Scene {
    let ground = (
        "ground".to_owned(),
        Written::default().with(&at(0.0, -0.5, 0.0)).with(&Solid {
            size: [4000.0, 1.0, 4000.0],
            ..Solid::default()
        }),
    );
    let around = |index: u32, count: u32, far: f64| {
        let way = f64::from(index) / f64::from(count) * std::f64::consts::TAU;

        [way.cos() * far, way.sin() * far]
    };
    let stalls = (0..STALLS).map(|index| {
        let [x, z] = around(index, STALLS, 30.0 + spread * f64::from(index % 7));

        (
            format!("stall-{index}"),
            Written::default()
                .with(&at(x, 0.0, z))
                .with(&Model {
                    file: "models/stall.glb".to_owned(),
                    ..Model::default()
                })
                .with(&Lamp::default()),
        )
    });
    let folk = (0..FOLK).map(|index| {
        let [x, z] = around(index, FOLK, 8.0 + spread * f64::from(index % 4));

        (
            format!("folk-{index}"),
            Written {
                name: Some(format!("Someone {index}")),
                ..Written::default()
                    .with(&at(x, 0.0, z))
                    .with(&Walker::default())
                    .with(&Model {
                        file: "models/someone.glb".to_owned(),
                        ..Model::default()
                    })
            },
        )
    });
    let crates = (0..CRATES).map(|index| {
        let [x, z] = around(index, CRATES, 4.0 + spread * f64::from(index % 3));

        (
            format!("crate-{index}"),
            Written::default()
                .with(&Place {
                    bearing: 20.0,
                    pitch: 30.0,
                    ..at(x, 3.0 + f64::from(index) * 3.0, z)
                })
                .with(&Solid::default())
                .with(&Body::default()),
        )
    });

    Scene {
        entities: [ground]
            .into_iter()
            .chain(stalls)
            .chain(folk)
            .chain(crates)
            .map(|(name, written)| (Id::new(&name).expect("an id"), written))
            .collect(),
        ..Scene::default()
    }
}

fn market_day_of(scene: &Scene) -> Game {
    let mut game = Game::default();

    game.every_step(Fixed::Step, folk_amble);
    game.begin(scene).expect("a scene");

    for index in 0..FOLK {
        let id = Id::new(&format!("folk-{index}")).expect("an id");
        let someone = game
            .world
            .resource::<laurus_scene::Known>()
            .entity(&id)
            .expect("someone");

        game.world
            .entity_mut(someone)
            .insert(Ambles(index as f32 / FOLK as f32));
    }

    game
}

fn told_of_a_market_day(spread: f64, has_a_figure: bool) -> [usize; 2] {
    let mut scene = market(spread);

    if has_a_figure {
        scene.entities.extend(someone(2, [0.0, 0.0, 2.0]));
    }

    let mut played = Played::by(market_day_of(&scene), Game::default(), Weather::FAIR);

    assert!(played.until(|played| played.guest.world.resource::<Net>().is_told_the_world()));

    let first = played.middle.bytes_from_the_host;

    played.frames(FRAMES_LOOKED_AT);

    let of_a_second = (played.middle.bytes_from_the_host - first) * 60 / FRAMES_LOOKED_AT;

    [first, of_a_second]
}

#[test]
fn a_market_day_is_told_in_a_fraction_of_the_bytes_its_changes_took_as_text() {
    let [first, of_a_second] = told_of_a_market_day(10.0, false);
    let [first_spread, of_a_second_spread] = told_of_a_market_day(250.0, true);

    assert!(first * 2 < FIRST_TOLD_AS_TEXT, "{first}");
    assert!(first_spread < first, "{first_spread} {first}");
    assert!(of_a_second * 8 < TOLD_A_SECOND_AS_TEXT, "{of_a_second}");
    assert!(of_a_second_spread * 2 < of_a_second, "{of_a_second_spread}");
}
