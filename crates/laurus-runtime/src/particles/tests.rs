use std::{f64::consts::TAU, fs, sync::Arc, thread::sleep, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::{DVec3, Vec3};
use laurus_fuzz::Scratch;
use laurus_net::Key;
use laurus_render::{AtASurface, Emitter, MOST_KNOTS};
use laurus_scene::{
    Between, Clock, Effect, Flat, Id, Known, Particles, Place, Scene, Standing, Whole, Wind,
    Written,
    effect::{EffectFile, Others},
};
use laurus_script::{Faults, Script, Scripts};

use super::{
    KnownEffects,
    effects::{KnownEffect, an_effect_waits_to_begin},
    emitters_into, the_tried_go_on, tries_out,
};
use crate::{
    course::Kept,
    game::Game,
    motion::Value,
    net::{Net, Role},
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{self, Saved},
    stage::begun_or_come_back,
};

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

    emitters_into(&mut game.world, |_, _| None, &mut emitters);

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

    emitters_into(&mut game.world, |_, _| None, &mut emitters);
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

const FIREWORKS: &str = include_str!("../../../../scenes/effects/fireworks.toml");
const FIRE: &str = include_str!("../../../../scenes/effects/fire.toml");
const HEIGHT: &str = "how-high";
const PLAYED: &str = "played.toml";
const BANG: &str = r#"laurus = "effect"
version = 1

[nodes.goes]
is = "births"
a_second = 60
burst = 20
waits = 0.5
goes_on = 1

[nodes.bang]
is = "emitter"
births = "goes"
life = 5
"#;

fn knows(game: &mut Game, text: &str) {
    let nodes = EffectFile::read(text).expect("an effect").nodes().clone();

    let known = KnownEffect {
        nodes,
        others: Others::new(),
        is_a_draft: false,
    };

    game.world
        .resource_mut::<KnownEffects>()
        .0
        .insert(PLAYED.to_owned(), Arc::new(known));
}

fn playing(text: &str) -> (Game, Entity) {
    let mut game = Game::default();

    knows(&mut game, text);

    let effect = Effect {
        file: PLAYED.to_owned(),
        ..Effect::default()
    };
    let entity = game.world.spawn((standing(), effect)).id();

    game.advance(Duration::ZERO);

    (game, entity)
}

fn all(game: &mut Game) -> Vec<Emitter> {
    let mut emitters = Vec::new();

    emitters_into(&mut game.world, |_, _| None, &mut emitters);
    emitters
}

fn births_of(game: &mut Game) -> f64 {
    let emitters = all(game);
    let trail = &emitters[0].trail;

    trail[trail.len() - 1].births
}

#[test]
fn every_emitter_of_an_effect_is_let_go_with_what_lets_it_go() {
    let (mut fire, _) = playing(FIRE);
    let (mut fireworks, _) = playing(FIREWORKS);

    let burns = all(&mut fire);
    let bursts = all(&mut fireworks);

    let let_go = |emitter: &Emitter| {
        emitter
            .course
            .as_ref()
            .is_some_and(|course| course.let_go.is_some())
    };

    assert_eq!(burns.len(), 3);
    assert!(burns.iter().all(|emitter| emitter.count() > 10));
    assert_eq!(bursts.len(), 3);
    assert_eq!(bursts.iter().filter(|emitter| let_go(emitter)).count(), 2);
}

#[test]
fn an_effect_is_let_go_the_same_at_any_frame_rate() {
    let gone = |frames: u32, each: Duration| {
        let (mut game, _) = playing(FIREWORKS);

        for _ in 0..frames {
            game.advance(each);
        }

        all(&mut game)
    };
    let smooth = gone(200, Duration::from_millis(5));
    let rough = gone(20, Duration::from_millis(50));

    for (one, other) in smooth.iter().zip(&rough) {
        assert_eq!(one.whose, other.whose);
        assert_eq!(one.count(), other.count());
        assert_eq!(one.puffs, other.puffs);
    }
}

#[test]
fn a_value_below_an_effect_is_heeded_as_it_goes_on() {
    let (mut game, entity) = playing(FIRE);

    let value = game
        .world
        .spawn((
            Value {
                name: HEIGHT.to_owned(),
                number: 0.5,
                ..Value::default()
            },
            ChildOf(entity),
        ))
        .id();
    let fastest = |game: &mut Game| {
        game.advance(A_SIXTIETH);

        all(game)
            .iter()
            .map(|emitter| emitter.puffs.speed)
            .fold(f32::INFINITY, f32::min)
    };

    assert!((fastest(&mut game) - 0.5).abs() < 1e-6);

    game.world.get_mut::<Value>(value).expect("a value").number = 0.8;

    assert!((fastest(&mut game) - 0.8).abs() < 1e-6);
}

#[test]
fn an_effect_changed_as_it_plays_goes_on_from_where_it_is() {
    let (mut game, _) = playing(FIRE);

    for _ in 0..60 {
        game.advance(A_SIXTIETH);
    }

    let before = all(&mut game);

    knows(&mut game, &FIRE.replace("a_second = 110", "a_second = 220"));
    game.advance(A_SIXTIETH);

    let after = all(&mut game);

    assert_eq!(before.len(), after.len());

    for (before, after) in before.iter().zip(&after) {
        let [was, is] = [before, after].map(|emitter| *emitter.trail.last().expect("a knot"));

        assert_eq!(before.whose, after.whose);
        assert!(is.seconds > was.seconds);
        assert!(is.births >= was.births && is.births < was.births + 5.0);
    }

    knows(
        &mut game,
        &FIRE.replace("speed = \"how-high\"", "speed = \"nothing\""),
    );
    game.advance(A_SIXTIETH);

    assert_eq!(all(&mut game).len(), after.len());
}

#[test]
fn what_waits_and_ends_is_let_go_within_its_time_and_again_as_it_is_asked() {
    let (mut game, entity) = playing(BANG);
    let after = |game: &mut Game, steps: u32| {
        for _ in 0..steps {
            game.advance(A_SIXTIETH);
        }

        births_of(game)
    };
    let is_near = |found: f64, wanted: f64| {
        assert!((found - wanted).abs() < 1.5, "{found} for {wanted}");
    };

    is_near(after(&mut game, 28), 0.0);
    is_near(after(&mut game, 32), 50.0);
    is_near(after(&mut game, 120), 80.0);

    game.world
        .get_mut::<Effect>(entity)
        .expect("an effect")
        .let_go += 1;

    is_near(after(&mut game, 20), 80.0);
    is_near(after(&mut game, 120), 160.0);
}

#[test]
fn a_faulty_effect_is_told_once_and_plays_once_it_is_put_right() {
    let (mut game, _) = playing(&FIRE.replace("speed = \"how-high\"", "speed = \"nothing\""));

    assert!(all(&mut game).is_empty());
    assert!(!an_effect_waits_to_begin(&mut game.world));

    knows(&mut game, FIRE);
    game.advance(A_SIXTIETH);

    assert_eq!(all(&mut game).len(), 3);
}

const TINTED: &str = r#"laurus = "effect"
version = 1

[nodes.tint]
is = "colour"
usual = [1, 0.2, 0.1]
offered = true

[nodes.goes]
is = "births"
a_second = 60

[nodes.looks]
is = "looks"
colour = "tint"

[nodes.glow]
is = "emitter"
births = "goes"
life = 1
look = "looks"
"#;
const TINTED_SCENE: &str = r#"laurus = "scene"
version = 1

[entities.glow]
place = {}
effect = { file = "played.toml" }

[entities.tint]
parent = "glow"
value = { name = "tint", is = "colour", colour = [1, 0.2, 0.1] }
"#;
const RECOLOURED_SCENE: &str = r#"laurus = "scene"
version = 1

[entities.glow]
place = {}
effect = { file = "played.toml" }

[entities.tint]
parent = "glow"
value = { name = "tint", is = "colour", colour = [1, 0.2, 0.1] }

[entities.show]
cutscene = { plays = true, lasts = 2 }

[entities.recolour]
parent = "show"
lane = { of = "tint", sets = "value.colour", keys = "0.5 0.2 0.4 0.8\n1.5 0.8 0.2 0.4" }
"#;
const ORIGINAL_COLOUR: [f32; 3] = [1.0, 0.2, 0.1];
const CHANGED_COLOUR: [f32; 3] = [0.1, 0.8, 0.6];

fn colour_of(game: &mut Game) -> Option<Vec3> {
    all(game)
        .into_iter()
        .next()
        .map(|emitter| emitter.puffs.aged[0].colour)
}

fn is_colour(found: Option<Vec3>, wanted: [f32; 3]) -> bool {
    found.is_some_and(|found| (found - Vec3::from_array(wanted)).length() < 1e-4)
}

fn both_until(
    host: &mut Game,
    client: &mut Game,
    mut holds: impl FnMut(&mut Game, &mut Game) -> bool,
) -> bool {
    for _ in 0..500 {
        host.advance(A_SIXTIETH);
        client.advance(A_SIXTIETH);
        sleep(Duration::from_millis(1));

        if holds(host, client) {
            return true;
        }
    }

    false
}

#[test]
fn a_colour_value_set_on_the_host_is_the_colour_of_the_effect_for_who_joined() {
    let mut host = Game::default();
    let mut client = Game::default();
    let scene = Scene::read(TINTED_SCENE, host.registry()).expect("a scene");

    knows(&mut host, TINTED);
    knows(&mut client, TINTED);
    host.begin(&scene).expect("host scene");
    client.begin(&Scene::default()).expect("client scene");

    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let expects = hosting.key();
    let port = hosting.address().expect("an address").port();

    host.world.insert_resource(hosting);
    client.world.insert_resource(
        Net::of(
            Role::Joins {
                at: ([127, 0, 0, 1], port).into(),
                expects: Some(expects),
            },
            Key::new().expect("a key"),
        )
        .expect("joining"),
    );

    let joined_with_original = both_until(&mut host, &mut client, |_, client| {
        is_colour(colour_of(client), ORIGINAL_COLOUR)
    });

    assert!(joined_with_original);
    assert!(!is_colour(colour_of(&mut client), CHANGED_COLOUR));

    let tint = host
        .world
        .resource::<Known>()
        .entity(&Id::new("tint").expect("an id"))
        .expect("a value");

    host.world.get_mut::<Value>(tint).expect("a value").colour = CHANGED_COLOUR;

    let joined_with_changed = both_until(&mut host, &mut client, |_, client| {
        is_colour(colour_of(client), CHANGED_COLOUR)
    });

    assert!(joined_with_changed);
    assert!(is_colour(colour_of(&mut host), CHANGED_COLOUR));
    assert!(is_colour(colour_of(&mut client), CHANGED_COLOUR));
}

#[test]
fn a_colour_value_saved_and_loaded_is_still_the_colour_of_the_effect() {
    let scratch = Scratch::made();
    let scene_path = scratch.path("scene.toml");

    scratch.write("scene.toml", TINTED_SCENE.as_bytes());

    let mut game = Game::default();
    let mut files = PrefabFiles::within(Roots::of(&scene_path, None, scratch.folder()))
        .leaving_regions_folded();

    let began = Arc::new(
        files
            .opened_with_regions(&scene_path, game.registry())
            .expect("a scene"),
    );

    knows(&mut game, TINTED);
    begun_or_come_back(&mut game, &began, files, None).expect("begun");
    game.advance(A_SIXTIETH);

    let before = colour_of(&mut game);

    assert!(is_colour(before, ORIGINAL_COLOUR));
    assert!(!is_colour(before, CHANGED_COLOUR));

    let tint = game
        .world
        .resource::<Known>()
        .entity(&Id::new("tint").expect("an id"))
        .expect("a value");

    game.world.get_mut::<Value>(tint).expect("a value").colour = CHANGED_COLOUR;
    game.advance(A_SIXTIETH);

    assert!(is_colour(colour_of(&mut game), CHANGED_COLOUR));

    let save_path = scratch.path("save.toml");
    let taken = with_the_regions(&mut game.world, |regions, world| {
        saves::taken(world, regions, "scene.toml", &began, &Kept::default())
    });

    taken.written_to(&save_path).expect("a save");

    let saved = fs::read_to_string(&save_path).expect("a save");
    let mut loaded = Game::default();
    let files = PrefabFiles::within(Roots::of(&scene_path, None, scratch.folder()))
        .leaving_regions_folded();

    let save = Saved::understood(&saved, loaded.registry()).expect("understood");

    knows(&mut loaded, TINTED);
    begun_or_come_back(&mut loaded, &began, files, Some(save)).expect("loaded");
    loaded.advance(A_SIXTIETH);

    assert!(is_colour(colour_of(&mut loaded), CHANGED_COLOUR));
    assert!(!is_colour(colour_of(&mut loaded), ORIGINAL_COLOUR));
}

#[test]
fn a_cutscene_lane_keying_a_colour_value_leads_the_effect_at_any_frame_rate() {
    let scene = Scene::read(RECOLOURED_SCENE, Game::default().registry()).expect("a scene");
    let first_moment = [0.26, 0.38, 0.76];
    let between_moments = [0.5, 0.3, 0.6];
    let second_moment = [0.8, 0.2, 0.4];

    let sampled = |rate: u32| {
        let mut game = Game::default();
        let frame = Duration::from_secs(1) / rate;

        knows(&mut game, TINTED);
        game.begin(&scene).expect("a scene");

        let mut at = |frames: u32| {
            for _ in 0..frames {
                game.advance(frame);
            }

            colour_of(&mut game).expect("an emitter")
        };

        let before = at(rate / 5);
        let first = at(rate * 2 / 5);
        let between = at(rate * 2 / 5);
        let second = at(rate * 3 / 5);

        [before, first, between, second]
    };

    let at_thirty = sampled(30);
    let at_sixty = sampled(60);

    for samples in [at_thirty, at_sixty] {
        assert!(is_colour(Some(samples[0]), ORIGINAL_COLOUR), "{samples:?}");
        assert!(!is_colour(Some(samples[0]), first_moment), "{samples:?}");
        assert!(is_colour(Some(samples[1]), first_moment), "{samples:?}");
        assert!(is_colour(Some(samples[2]), between_moments), "{samples:?}");
        assert!(is_colour(Some(samples[3]), second_moment), "{samples:?}");
    }

    for (slow, fast) in at_thirty.iter().zip(&at_sixty) {
        assert!((*slow - *fast).length() < 1e-4, "{slow} {fast}");
    }
}
