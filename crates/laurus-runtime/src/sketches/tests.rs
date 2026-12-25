use std::{env, path::Path, time::Duration};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_core::{Is, Read, ReadId, Reading};
use laurus_interface::Speech;
use laurus_platform::Size;
use laurus_render::{Area, Exposure, Grading, Lens, Shutter, View};
use laurus_scene::{Clock, Id, Known, Place, Scene, Standing, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{MOST_LINES, MOST_WATCHED, MOST_WORDS, Sketched, Sketches, VERBS};
use crate::{
    Validation,
    game::{Game, STEP},
    interface::Screen,
    roots::Roots,
    watch::Watcher,
    without_a_window,
};

const FILE: &str = "sketcher.rhai";
const VIEW: View = View {
    position: DVec3::ZERO,
    toward: Vec3::NEG_Z,
    up: Vec3::Y,
    vertical_field: 1.0,
    exposure: Exposure::Metered { brighter: 0.0 },
    white: None,
    flat: None,
    grade: Grading::NONE,
    lens: Lens::NONE,
    shutter: Shutter::NONE,
};
const THE_GAMES_OWN: Read = Read {
    id: ReadId(7),
    is: Is::Words,
    name: String::new(),
    says: String::new(),
    described: String::new(),
    at: [0.0; 2],
    size: [0.0; 2],
    holds: Vec::new(),
    speaks_up: false,
    is_off: false,
};

fn at(place: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at: place,
        ..Place::default()
    })
}

fn played(text: &str, sketches: bool) -> Game {
    let mut game = Game::default();

    game.shows_sketches(sketches);
    game.world
        .resource_mut::<Scripts>()
        .read(FILE, text)
        .expect("a script");

    let scene = Scene {
        entities: [
            (
                Id::new("me").expect("an id"),
                at([1.0, 0.0, 0.0]).with(&Script {
                    file: FILE.into(),
                    ..Script::default()
                }),
            ),
            (Id::new("door").expect("an id"), at([0.0, 0.0, -6.0])),
        ]
        .into(),
        ..Scene::default()
    };

    game.begin(&scene).expect("a scene");

    game
}

fn faults(game: &Game) -> Vec<String> {
    game.world
        .resource::<Faults>()
        .0
        .iter()
        .map(|(_, fault)| fault.to_string())
        .collect()
}

fn marks(game: &Game) -> usize {
    game.world.resource::<Sketches>().marks().len()
}

fn watched(game: &Game) -> Vec<(String, String)> {
    game.world
        .resource::<Sketches>()
        .watched()
        .map(|(name, says)| (name.to_owned(), says.to_owned()))
        .collect()
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it stands there")
}

#[test]
fn what_is_drawn_for_some_seconds_is_there_as_long_at_any_frame_rate_and_gone_after() {
    let lasts = |a_second: u32| {
        let mut game = played("fn begins() { draw_ball(me, 1, vec(1, 1, 1), 0.5); }", true);
        let mut lasted = Duration::ZERO;
        let frame = Duration::from_secs(1) / a_second;

        while marks(&game) > 0 && lasted < Duration::from_secs(2) {
            game.advance(frame);
            lasted += frame;
        }

        assert_eq!(faults(&game), Vec::<String>::new());

        (lasted.as_secs_f64(), frame.as_secs_f64())
    };

    for a_second in [15, 24, 60, 144, 500] {
        let (lasted, frame) = lasts(a_second);
        let late = lasted - 0.5;

        assert!(
            (-1e-6..=frame + STEP.as_secs_f64() + 1e-6).contains(&late),
            "{a_second}: {lasted}"
        );
    }
}

#[test]
fn what_is_drawn_for_a_frame_is_drawn_once_each_frame_wherever_it_is_asked_for() {
    for said in ["each_frame", "each_step"] {
        let script = format!("fn {said}(seconds) {{ draw_line(me, vec(0, 0, 0)); }}");

        for a_second in [20, 60, 144] {
            let mut game = played(&script, true);

            for frame in 0..60 {
                game.advance(Duration::from_secs(1) / a_second);

                let is_yet_to_step =
                    said == "each_step" && game.world.resource::<Clock>().steps == 0;

                assert_eq!(
                    marks(&game),
                    usize::from(!is_yet_to_step),
                    "{said} {a_second} {frame} {:?}",
                    faults(&game)
                );
            }
        }
    }
}

#[test]
fn what_is_drawn_for_a_frame_is_gone_once_nobody_asks_for_it() {
    let mut game = played(
        "let drawn = 0; fn each_frame(seconds) { if drawn < 3 { drawn += 1; draw_box(me, vec(1, 1, 1)); } }",
        true,
    );

    for _ in 0..5 {
        game.advance(STEP);
    }

    assert_eq!(faults(&game), Vec::<String>::new());
    assert_eq!(marks(&game), 0);
}

#[test]
fn a_game_that_is_paused_keeps_what_is_drawn_for_some_seconds() {
    let mut game = played(
        "fn begins() { draw_words(me, \"here\", vec(1, 1, 1), 0.2); watch(\"heard\", 3, 0.2); }",
        true,
    );

    game.world.resource_mut::<Clock>().is_paused = true;

    for _ in 0..100 {
        game.advance(STEP);
    }

    assert_eq!((marks(&game), watched(&game).len()), (1, 1));

    game.world.resource_mut::<Clock>().is_paused = false;

    for _ in 0..20 {
        game.advance(STEP);
    }

    assert_eq!((marks(&game), watched(&game).len()), (0, 0));
}

#[test]
fn nothing_is_drawn_or_watched_where_sketches_are_off_whatever_is_asked() {
    let mut game = played(
        "fn each_frame(seconds) { draw_ball(me, 1); watch(\"a\", 1, 5); }",
        false,
    );

    game.advance(STEP);

    assert_eq!(faults(&game), Vec::<String>::new());
    assert_eq!(*game.world.resource::<Sketches>(), Sketches::default());

    game.shows_sketches(true);
    game.advance(STEP);

    assert_eq!((marks(&game), watched(&game).len()), (1, 1));
}

#[test]
fn turning_sketches_off_lets_go_of_all_there_were() {
    let mut game = played("fn begins() { draw_ball(me, 1, vec(1, 1, 1), 50); }", true);

    assert_eq!(marks(&game), 1);

    game.shows_sketches(false);
    game.shows_sketches(true);

    assert_eq!(marks(&game), 0);
}

#[test]
fn no_more_is_kept_than_is_shown_and_that_some_is_left_out_is_known_until_it_is_not() {
    let mut game = played(
        "fn begins() {
            for each in 0..400 { draw_ball(vec(each, 0, 0), 1, vec(1, 1, 1), 0.1); }
            for each in 0..400 { draw_words(vec(each, 0, 0), each, vec(1, 1, 1), 0.1); }
            for each in 0..100 { watch(`value ${each}`, each, 0.1); }
        }",
        true,
    );

    let sketches = game.world.resource::<Sketches>();
    let lines: usize = sketches
        .marks()
        .iter()
        .map(|mark| mark.form.lines(&game.world).len())
        .sum();
    let words = sketches
        .marks()
        .iter()
        .filter(|mark| mark.form.lines(&game.world).is_empty())
        .count();

    assert_eq!(faults(&game), Vec::<String>::new());
    assert!(lines <= MOST_LINES && lines > MOST_LINES - 100, "{lines}");
    assert_eq!(words, MOST_WORDS);
    assert_eq!(sketches.watched().count(), MOST_WATCHED);
    assert!(sketches.leaves_some_out());

    for _ in 0..10 {
        game.advance(STEP);
    }

    let sketches = game.world.resource::<Sketches>();

    assert!(sketches.marks().is_empty() && !sketches.leaves_some_out());
}

#[test]
fn a_value_is_watched_as_it_is_said_and_the_last_said_by_a_name_stands() {
    let game = played(
        "fn begins() {
            watch(\"far\", 1.0 / 3.0, 9);
            watch(\"far\", 2.5000001, 9);
            watch(\"none\", -0.00001, 9);
            watch(\"who\", find(\"door\"), 9);
            watch(\"place\", stands_at(find(\"door\")), 9);
            watch(\"many\", [1, \"two\", #{ three: [4, [5, [6]]] }], 9);
            watch(\"long\", \"a\" + \"b\".repeated(500), 9);
        }
        fn repeated(times) { let all = \"\"; for each in 0..times { all += this; } all }",
        true,
    );

    assert_eq!(faults(&game), Vec::<String>::new());

    let watched = watched(&game);
    let says = |name: &str| {
        watched
            .iter()
            .find(|(of, _)| of == name)
            .map(|(_, says)| says.as_str())
            .unwrap_or_default()
    };

    assert_eq!(says("far"), "2.5");
    assert_eq!(says("none"), "0");
    assert_eq!(says("who"), "door");
    assert_eq!(says("place"), "0, 0, -6");
    assert_eq!(says("many"), "[1, two, three: [4, …]]");
    assert_eq!(says("long").chars().count(), 201);
}

#[test]
fn what_is_drawn_with_an_entity_for_a_frame_stands_where_that_is_shown() {
    let mut game = played(
        "fn each_frame(seconds) { draw_line(me, find(\"door\")); }",
        true,
    );

    let me = entity(&game, "me");

    game.advance(STEP);
    game.world.get_mut::<Standing>(me).expect("it stands").at.x = 40.0;

    let sketches = game.world.resource::<Sketches>();
    let [ends] = sketches.marks()[0].form.lines(&game.world)[..] else {
        panic!("one line");
    };

    assert_eq!(ends[0].x, 40.0);
    assert_eq!(ends[1].z, -6.0);
}

#[test]
fn every_example_runs_where_sketches_are_shown() {
    for verb in VERBS {
        let game = played(&format!("fn begins() {{ {} }}", verb.example), true);

        assert_eq!(faults(&game), Vec::<String>::new(), "{}", verb.example);
    }
}

#[test]
fn what_is_watched_is_told_to_a_screen_reader_after_what_the_game_shows_and_never_speaks_up() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let gpu = without_a_window(Validation::Off)
        .expect("a device")
        .compiling_once_used();
    let roots = Roots::of(Path::new("scene.toml"), None, Path::new("sources"));
    let area = Area::whole(Size {
        width: 640,
        height: 360,
    });

    let mut game = played("fn each_frame(seconds) { watch(\"height\", 1.5); }", true);
    let mut sketched = Sketched::new(&gpu, Screen::new(&gpu, roots, &Watcher::default()));

    let mut told = |game: &Game| {
        let mut reading = Reading {
            parts: vec![THE_GAMES_OWN],
            tops: vec![THE_GAMES_OWN.id],
            ..Reading::default()
        };

        sketched
            .follow(&game.world, (area, &VIEW), (&Speech::default(), 1.0))
            .expect("it is drawn");
        sketched.is_told_with(&mut reading);

        reading
    };

    game.advance(STEP);

    let while_shown = told(&game);

    game.shows_sketches(false);

    let while_hidden = told(&game);

    assert_eq!(while_shown.tops.len(), 2);
    assert_eq!(while_shown.tops[0], THE_GAMES_OWN.id);
    assert!(while_shown.parts.iter().all(|part| !part.speaks_up));
    assert!(
        while_shown
            .parts
            .iter()
            .any(|part| part.name == "height: 1.5" || part.says == "height: 1.5"),
        "{while_shown:?}"
    );
    assert_eq!(while_hidden.tops, [THE_GAMES_OWN.id]);
}
