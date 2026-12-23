use std::{f64::consts::TAU, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::DVec3;
use laurus_render::{AtASurface, Emitter, MOST_KNOTS};
use laurus_scene::{
    Between, Clock, Flat, Id, Particles, Place, Scene, Standing, Whole, Wind, Written,
};
use laurus_script::{Faults, Script, Scripts};

use super::{emitters_into, the_tried_go_on, tries_out};
use crate::game::Game;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const FILE: &str = "sparks.rhai";
const BURSTS_AND_STARTS: &str = "
let turns = 0;

fn each_step(seconds) {
    turns += 1;

    if turns == 2 { burst(me, 40); }
    if turns == 10 { start_particles(me); }
    if turns == 40 { stop_particles(me); }
}
";
const SAYS_WHAT_THEY_DO: &str = "
fn each_step(seconds) {
    me.particles.strikes = \"slides\";
    me.particles.keeps_along = 0.25;
}
";

fn steady() -> Particles {
    Particles {
        a_second: 60.0,
        life: 2.0,
        ..Particles::default()
    }
}

fn silent() -> Particles {
    Particles {
        plays: false,
        already_going: false,
        ..steady()
    }
}

fn standing() -> (Place, Standing, Between) {
    Default::default()
}

fn with(particles: Particles) -> (Game, Entity) {
    let mut game = Game::default();

    let entity = game.world.spawn((standing(), particles)).id();

    game.advance(Duration::ZERO);

    (game, entity)
}

fn begun_with(script: &str) -> Game {
    let mut game = Game::default();
    let scene = Scene {
        entities: [(
            Id::new("sparks").expect("an id"),
            Written::default()
                .with(&Place::default())
                .with(&silent())
                .with(&Script {
                    file: FILE.to_owned(),
                    ..Script::default()
                }),
        )]
        .into(),
        ..Scene::default()
    };

    game.world
        .resource_mut::<Scripts>()
        .read(FILE, script)
        .expect("a script");
    game.begin(&scene).expect("a scene");

    game
}

fn only(game: &mut Game) -> Emitter {
    let mut emitters = Vec::new();

    emitters_into(&mut game.world, |_| None, &mut emitters);

    assert_eq!(emitters.len(), 1);

    emitters.remove(0)
}

#[test]
fn what_is_going_already_is_seen_whole_in_the_first_frame() {
    let count = |already_going: bool| {
        let (mut game, _) = with(Particles {
            already_going,
            ..steady()
        });

        only(&mut game).count()
    };

    assert!((119..=120).contains(&count(true)), "{}", count(true));
    assert_eq!(count(false), 0);
}

#[test]
fn what_lets_go_steadily_keeps_two_knots_and_as_many_alive_however_long_it_goes() {
    let (mut game, _) = with(steady());

    for _ in 0..3600 {
        game.advance(A_SIXTIETH);
    }

    let emitter = only(&mut game);
    let [first, .., last] = emitter.trail.as_slice() else {
        panic!("{:?}", emitter.trail);
    };

    assert!(emitter.trail.len() <= 3, "{}", emitter.trail.len());
    assert!(last.seconds - first.seconds < 2.1, "{first:?} {last:?}");
    assert!(
        (119..=121).contains(&emitter.count()),
        "{}",
        emitter.count()
    );
}

#[test]
fn what_flies_about_and_bursts_keeps_no_more_knots_than_there_may_be_and_counts_right() {
    let (mut game, entity) = with(steady());
    let mut bursts = 0;

    for step in 0..900_u32 {
        let around = f64::from(step) / 60.0 * TAU;
        let mut place = game.world.get_mut::<Place>(entity).expect("a place");

        place.at = [around.cos() * 3.0, around.sin(), f64::from(step) * 0.1];

        if step % 150 == 149 {
            game.world
                .get_mut::<Particles>(entity)
                .expect("particles")
                .let_go += 100;
            bursts = step;
        }

        game.advance(A_SIXTIETH);

        assert!(only(&mut game).trail.len() <= MOST_KNOTS);
    }

    game.advance(A_SIXTIETH);

    let emitter = only(&mut game);

    assert_eq!(bursts, 899);
    assert!(
        (219..=222).contains(&emitter.count()),
        "{}",
        emitter.count()
    );
}

#[test]
fn the_same_is_let_go_however_long_the_frames_are_and_every_time() {
    let gone = |frames: u32, each: Duration| {
        let (mut game, entity) = with(Particles {
            already_going: false,
            burst: 7,
            ..steady()
        });

        game.world.spawn((Whole, Wind::default()));

        for frame in 0..frames {
            if frame * 2 == frames {
                game.world
                    .get_mut::<Particles>(entity)
                    .expect("particles")
                    .plays = false;
            }

            game.advance(each);
        }

        only(&mut game)
    };

    let smooth = gone(200, Duration::from_millis(5));
    let again = gone(200, Duration::from_millis(5));
    let rough = gone(20, Duration::from_millis(50));

    assert_eq!(smooth, again);
    assert_eq!(smooth.count(), rough.count());

    let [one, other] = [&smooth, &rough].map(|emitter| *emitter.trail.last().expect("a knot"));

    assert!((one.seconds - other.seconds).abs() < 1e-6);
    assert!((one.births - other.births).abs() < 1.01);
    assert!((one.blown - other.blown).length() < 1e-5);
    assert!((one.lagging - other.lagging).length() < 1e-5);
}

#[test]
fn a_game_paused_leaves_every_particle_where_it_is() {
    let (mut game, _) = with(steady());

    for _ in 0..30 {
        game.advance(A_SIXTIETH.mul_f32(0.7));
    }

    let before = only(&mut game);

    game.world.resource_mut::<Clock>().is_paused = true;

    for _ in 0..30 {
        game.advance(A_SIXTIETH);
    }

    assert_eq!(only(&mut game), before);
}

#[test]
fn a_script_bursts_starts_and_stops_them() {
    let mut game = begun_with(BURSTS_AND_STARTS);

    let mut counts = Vec::new();

    for _ in 0..60 {
        game.advance(A_SIXTIETH);
        counts.push(only(&mut game).count());
    }

    let faults = game.world.resource::<Faults>();

    assert!(faults.0.is_empty(), "{:?}", faults.0);
    assert_eq!(counts[0], 0);
    assert_eq!(counts[8], 40);
    assert!((68..=72).contains(&counts[45]), "{counts:?}");
    assert_eq!(counts[45], counts[59]);
}

#[test]
fn the_wind_carries_what_the_air_drags_as_if_it_had_always_blown() {
    let mut game = Game::default();

    game.world.spawn((
        Whole,
        Wind {
            toward: 90.0,
            speed: 4.0,
        },
    ));
    game.world.spawn((
        standing(),
        Particles {
            drag: 2.0,
            ..steady()
        },
    ));
    game.advance(Duration::ZERO);

    for _ in 0..240 {
        game.advance(A_SIXTIETH);
    }

    let emitter = only(&mut game);
    let (first, last) = (emitter.trail[0], emitter.trail[emitter.trail.len() - 1]);

    let blown = last.blown - first.blown;
    let wanted = DVec3::X * 4.0 * (last.seconds - first.seconds);

    assert!((blown - wanted).length() < 1e-6, "{blown} {wanted}");
    assert!((last.lagging - DVec3::X * 2.0).length() < 1e-6);
}

#[test]
fn in_a_world_that_stands_still_only_what_is_chosen_goes_on() {
    let mut game = Game::default();

    let above = game
        .world
        .spawn((standing(), Id::new("fire").expect("an id")))
        .id();

    game.world.spawn((standing(), steady(), ChildOf(above)));
    game.stand();

    let mut goes = |chosen: &[Id]| {
        tries_out(&mut game.world, chosen);

        for _ in 0..30 {
            the_tried_go_on(&mut game.world, A_SIXTIETH);
            game.stand();
        }

        only(&mut game).trail.last().expect("a knot").seconds
    };

    let unchosen = goes(&[]);
    let chosen = goes(&[Id::new("fire").expect("an id")]);
    let left = goes(&[]);

    assert!(
        (unchosen + A_SIXTIETH.as_secs_f64()).abs() < 1e-9,
        "{unchosen}"
    );
    assert!(chosen > 0.4, "{chosen}");
    assert!((left - unchosen).abs() < 1e-9, "{left}");
}

fn striking(strikes: &str, splashes: &str) -> Particles {
    Particles {
        strikes: strikes.to_owned(),
        splashes: splashes.to_owned(),
        ..steady()
    }
}

fn those_that_strike(game: &mut Game) -> Vec<Emitter> {
    let mut emitters = Vec::new();

    emitters_into(&mut game.world, |_| None, &mut emitters);
    emitters.retain(|emitter| emitter.meets.is_some());

    emitters
}

#[test]
fn what_a_part_says_of_striking_is_handed_on_with_the_splash_it_names() {
    let mut game = Game::default();

    for (strikes, splashes) in [
        ("passes", "drops"),
        ("bounces", "drops"),
        ("slides", "nobody"),
        ("stays", ""),
        ("goes", "drops"),
    ] {
        game.world.spawn((standing(), striking(strikes, splashes)));
    }

    game.world.spawn((
        standing(),
        Id::new("drops").expect("an id"),
        Particles {
            burst: 5,
            ..silent()
        },
    ));
    game.advance(Duration::ZERO);

    let mut told: Vec<(u32, Option<u32>)> = those_that_strike(&mut game)
        .into_iter()
        .filter_map(|emitter| emitter.meets)
        .map(|meets| (meets.does as u32, meets.splash.map(|splash| splash.drops)))
        .collect();

    told.sort_unstable();

    assert_eq!(
        told,
        [
            (AtASurface::Bounces as u32, Some(5)),
            (AtASurface::Slides as u32, None),
            (AtASurface::Stays as u32, None),
            (AtASurface::Goes as u32, Some(5)),
        ]
    );
}

#[test]
fn in_a_flat_scene_none_meets_anything() {
    let mut game = Game::default();

    game.world.spawn((standing(), striking("bounces", "")));
    game.advance(Duration::ZERO);

    assert_eq!(those_that_strike(&mut game).len(), 1);

    game.world.spawn((Whole, Flat::default()));
    game.advance(Duration::ZERO);

    assert!(those_that_strike(&mut game).is_empty());
}

#[test]
fn a_script_says_what_they_do_where_they_strike() {
    let mut game = begun_with(SAYS_WHAT_THEY_DO);

    game.advance(A_SIXTIETH);

    let faults = game.world.resource::<Faults>();

    assert!(faults.0.is_empty(), "{:?}", faults.0);

    let meets = those_that_strike(&mut game)
        .remove(0)
        .meets
        .expect("what was asked");

    assert_eq!(meets.does, AtASurface::Slides);
    assert_eq!(meets.keeps_along.to_bits(), 0.25_f32.to_bits());
}
