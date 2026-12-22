use laurus_physics::{Body, Fluid, Solid};
use laurus_scene::{Id, Tide, Water, Whole, Wind, Written};

use super::{
    middle::Weather,
    played::{A_FRAME, Played, at, begun, entity, floor, id, shown, someone},
};
use crate::game::Game;

fn a_raft_at_sea() -> Vec<(Id, Written)> {
    let hangs = |parent: &str, stands| {
        Written {
            parent: Some(id(parent)),
            ..Written::default()
        }
        .with(&at(stands))
    };
    let sea = Written::default().with(&at([0.0; 3])).with(&Water {
        wide: 200.0,
        long: 200.0,
        ..Water::default()
    });
    let lifts = hangs("sea", [0.0, -10.0, 0.0])
        .with(&Solid {
            size: [200.0, 20.0, 200.0],
            ..Solid::default()
        })
        .with(&Fluid::default());
    let raft = Written::default()
        .with(&at([10.0, 0.0, 10.0]))
        .with(&Solid {
            size: [2.0, 0.4, 2.0],
            ..Solid::default()
        })
        .with(&Body {
            kilograms: Some(800.0),
            ..Body::default()
        });
    let (floor, sunk) = floor();

    [
        (floor, sunk.with(&at([0.0, -30.0, 0.0]))),
        (id("sea"), sea),
        (id("lifts"), lifts),
        (id("raft"), raft),
    ]
    .into_iter()
    .chain(someone(1, [0.0, -29.5, 0.0]))
    .chain(someone(2, [3.0, -29.5, 0.0]))
    .collect()
}

fn blows(game: &mut Game) {
    game.world.spawn((
        Whole,
        Wind {
            toward: 90.0,
            speed: 9.0,
        },
    ));
}

fn sea_of(game: &Game) -> f64 {
    game.world.resource::<Tide>().shown
}

#[test]
fn who_joined_sees_what_floats_ride_the_very_waves_it_rode_on_the_host() {
    let mut host = begun(a_raft_at_sea(), "");

    blows(&mut host);

    for _ in 0..500 {
        host.advance(A_FRAME);
    }

    let mut guest = begun(a_raft_at_sea(), "");

    blows(&mut guest);

    let mut played = Played::by(host, guest, Weather::FOUL);

    played.is_seated();
    played.frames(120);

    assert!(entity(&played.guest, "raft").is_some());

    let mut rode: Vec<(f64, f64)> = Vec::new();
    let mut span = [f64::INFINITY, f64::NEG_INFINITY];
    let mut before = sea_of(&played.guest);

    for frame in 0..400 {
        played.frame();
        rode.push((sea_of(&played.host), shown(&played.host, "raft").y));

        let now = sea_of(&played.guest);
        let went = now - before;

        before = now;

        if frame < 60 {
            continue;
        }

        let high = shown(&played.guest, "raft").y;
        let there = rode
            .windows(2)
            .find(|pair| pair[1].0 >= now)
            .map(|pair| {
                let share = (now - pair[0].0) / (pair[1].0 - pair[0].0);

                pair[0].1 + (pair[1].1 - pair[0].1) * share
            })
            .expect("a wave the host saw");

        span = [span[0].min(high), span[1].max(high)];

        assert!((0.0..0.03).contains(&went), "{went}");
        assert!((high - there).abs() < 0.03, "{high} and {there}");
    }

    assert!(span[1] - span[0] > 0.3, "{span:?}");
}
