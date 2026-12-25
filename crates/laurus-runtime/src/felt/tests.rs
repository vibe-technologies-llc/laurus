use std::{collections::BTreeMap, fs, sync::Arc, time::Duration};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_fuzz::Scratch;
use laurus_physics::{Solid, rests};
use laurus_scene::{Id, Known, Place, Scene, Unfolded};
use laurus_script::{Faults, MOST_IN_A_LIST, Said, Scripts, script_keeps_the};

use crate::{
    course::Kept,
    game::Game,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{Saved, taken},
    stage::begun_or_come_back,
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const A_SECOND: usize = 60;
const SCENE: &str = "scene.toml";
const FEELS: &str = "feels.rhai";
const HEARS_ALL: &str = r#"
let heard = [];
let left = [];
let now = [];

fn touches(other, blow) {
    blow.other = other.id;
    heard.push(blow);
}

fn lets_go(other) { left.push(other.id); }

fn each_frame(seconds) {
    now = [];

    for thing in touching(me) { now.push(thing.id); }
}
"#;
const HEARS_WHO: &str = "let heard = [];\nfn touches(other) { heard.push(other.id); }\n";
const HEARS_EITHER: &str = "let heard = [];\nfn touches(other) { heard.push(1); }\nfn touches(other, blow) { heard.push(2); }\n";
const A_FLOOR: &str = r#"
[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [50.0, 1.0, 50.0]
script.file = "feels.rhai"
"#;
const A_BALL: &str = r#"
[entities.ball]
place.at = [0.0, 5.0, 0.0]
solid = { shape = "ball", size = [1.0, 1.0, 1.0] }
body.kilograms = 2.0
script.file = "feels.rhai"
"#;
const A_GATE: &str = r#"
[entities.gate]
place.at = [0.0, 1.0, 0.0]
solid = { size = [2.0, 1.0, 2.0], lets_through = true }
script.file = "feels.rhai"
"#;

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn written(entities: &[&str]) -> String {
    format!("laurus = \"scene\"\nversion = 1\n{}", entities.concat())
}

fn known(script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read(FEELS, script)
        .expect("a script");
    game
}

fn begun(script: &str, entities: &[&str]) -> Game {
    let mut game = known(script);

    let scene = Scene::read(&written(entities), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn runs(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(A_SIXTIETH);
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn entity(game: &Game, text: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(text))
        .expect("it is known")
}

fn kept(game: &Game, of: &str, variable: &str) -> Vec<Said> {
    match script_keeps_the(&game.world, entity(game, of), variable) {
        Some(Said::List(all)) => all,
        other => panic!("{other:?}"),
    }
}

fn texts(all: &[&str]) -> Vec<Said> {
    all.iter()
        .map(|text| Said::Text((*text).to_owned()))
        .collect()
}

fn blows(game: &Game, of: &str) -> Vec<Blow> {
    kept(game, of, "heard")
        .into_iter()
        .map(|said| match said {
            Said::Table(all) => Blow(all),
            other => panic!("{other:?}"),
        })
        .collect()
}

struct Blow(BTreeMap<String, Said>);

impl Blow {
    fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    fn vector(&self, name: &str) -> DVec3 {
        match self.0.get(name) {
            Some(Said::Vector(vector)) => *vector,
            other => panic!("{other:?}"),
        }
    }

    fn number(&self, name: &str) -> f64 {
        match self.0.get(name) {
            Some(Said::Number(number)) => *number,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn each_of_two_is_told_where_and_how_hard_they_met_and_its_own_way_out_of_the_other() {
    let mut game = begun(HEARS_ALL, &[A_FLOOR, A_BALL]);

    runs(&mut game, 2 * A_SECOND);

    let (of_the_ball, of_the_floor) = (blows(&game, "ball"), blows(&game, "floor"));

    let (landed, bore) = (&of_the_ball[0], &of_the_floor[0]);
    let fell_at = (2.0 * 9.81 * 4.5_f64).sqrt();

    assert_eq!((of_the_ball.len(), of_the_floor.len()), (1, 1));
    assert_eq!(
        landed.names(),
        ["at", "facing", "made_of", "other", "push", "speed"]
    );

    assert_eq!(
        landed.0.get("made_of"),
        Some(&Said::Text("stone".to_owned()))
    );
    assert!(landed.vector("at").distance(DVec3::ZERO) < 0.2);
    assert!(landed.vector("facing").distance(DVec3::Y) < 1e-3);
    assert!(bore.vector("facing").distance(DVec3::NEG_Y) < 1e-3);

    assert!((landed.number("speed") - fell_at).abs() < 0.2);
    assert!((landed.number("push") - 2.0 * fell_at).abs() < 0.8);
    assert_eq!(landed.number("speed"), bore.number("speed"));
    assert_eq!(landed.number("push"), bore.number("push"));
}

#[test]
fn a_script_that_takes_only_the_other_is_called_as_it_ever_was() {
    let mut game = begun(HEARS_WHO, &[A_FLOOR, A_BALL]);

    runs(&mut game, 2 * A_SECOND);

    assert_eq!(kept(&game, "ball", "heard"), texts(&["floor"]));
    assert_eq!(kept(&game, "floor", "heard"), texts(&["ball"]));
}

#[test]
fn of_a_script_that_writes_both_only_the_one_that_takes_the_blow_is_called() {
    let mut game = begun(HEARS_EITHER, &[A_FLOOR, A_BALL]);

    runs(&mut game, 2 * A_SECOND);

    assert_eq!(kept(&game, "ball", "heard"), [Said::Count(2)]);
}

#[test]
fn what_only_passes_through_is_told_where_and_nothing_of_a_blow() {
    let mut game = begun(HEARS_ALL, &[A_BALL, A_GATE]);

    runs(&mut game, 2 * A_SECOND);

    let came = blows(&game, "ball");

    assert_eq!(came.len(), 1);
    assert_eq!(came[0].names(), ["at", "made_of", "other"]);
    assert!((0.5..=1.5).contains(&came[0].vector("at").y));
    assert_eq!(kept(&game, "ball", "left"), texts(&["gate"]));
    assert_eq!(kept(&game, "ball", "now"), []);
}

#[test]
fn what_touches_now_is_what_came_and_has_not_let_go_in_the_order_of_ids() {
    let mut game = begun(HEARS_ALL, &[A_FLOOR, A_BALL, A_GATE]);

    for _ in 0..3 * A_SECOND {
        runs(&mut game, 1);

        for who in ["ball", "floor", "gate"] {
            let mut now: Vec<String> = blows(&game, who)
                .into_iter()
                .map(|blow| format!("{:?}", blow.0["other"]))
                .collect();

            for gone in kept(&game, who, "left") {
                let gone = format!("{gone:?}");
                let at = now.iter().position(|came| *came == gone);

                now.remove(at.expect("it came before it left"));
            }

            now.sort();

            let said: Vec<String> = kept(&game, who, "now")
                .iter()
                .map(|other| format!("{other:?}"))
                .collect();

            assert_eq!(said, now, "{who}");
        }
    }

    assert_eq!(kept(&game, "ball", "now"), texts(&["floor", "gate"]));
}

fn come_back(save: Option<&str>) -> (Game, Arc<Unfolded>) {
    let scratch = Scratch::made();
    let mut game = known(HEARS_ALL);

    scratch.write(SCENE, written(&[A_FLOOR, A_BALL, A_GATE]).as_bytes());

    let mut files = PrefabFiles::within(Roots::of(&scratch.path(SCENE), None, scratch.folder()));

    let began = files
        .opened_with_regions(&scratch.path(SCENE), game.registry())
        .expect("a scene");
    let save = save.map(|save| Saved::understood(save, game.registry()).expect("a save"));

    begun_or_come_back(&mut game, &began, files, save).expect("a game");

    (game, Arc::new(began))
}

fn saved(game: &mut Game, began: &Arc<Unfolded>) -> String {
    let scratch = Scratch::made();
    let path = scratch.path("save.toml");

    with_the_regions(&mut game.world, |regions, world| {
        taken(world, regions, SCENE, began, &Kept::default())
    })
    .written_to(&path)
    .expect("a save");

    fs::read_to_string(path).expect("a save")
}

#[test]
fn what_lies_in_touch_as_a_game_is_saved_is_touching_as_it_comes_back_and_not_told_again() {
    for (seconds, first) in [2, 12]
        .into_iter()
        .flat_map(|seconds| [(seconds, A_SIXTIETH), (seconds, A_SIXTIETH / 4)])
    {
        let (mut game, began) = come_back(None);

        runs(&mut game, seconds * A_SECOND);

        let heard = kept(&game, "ball", "heard").len();
        let save = saved(&mut game, &began);

        let (mut back, _) = come_back(Some(&save));

        back.advance(first);
        runs(&mut back, 2);

        assert_eq!(kept(&back, "ball", "now"), texts(&["floor", "gate"]));

        runs(&mut back, 2 * A_SECOND);

        assert_eq!(heard, 2);
        assert_eq!(kept(&back, "ball", "heard").len(), heard);
        assert_eq!(kept(&back, "ball", "left"), []);
        assert_eq!(kept(&back, "ball", "now"), texts(&["floor", "gate"]));
        assert_eq!(kept(&back, "floor", "now"), texts(&["ball"]));
    }
}

#[test]
fn what_sleeps_is_still_touched() {
    let mut game = begun(HEARS_ALL, &[A_FLOOR, A_BALL, A_GATE]);

    runs(&mut game, 12 * A_SECOND);

    let ball = entity(&game, "ball");

    assert!(rests(&game.world, ball));
    assert_eq!(kept(&game, "ball", "now"), texts(&["floor", "gate"]));
    assert_eq!(kept(&game, "gate", "now"), texts(&["ball"]));
}

#[test]
fn who_is_taken_away_is_touched_no_more_and_whose_solid_goes_lets_go_once() {
    let mut game = begun(HEARS_ALL, &[A_FLOOR, A_BALL, A_GATE]);

    runs(&mut game, 3 * A_SECOND);

    let (gate, floor) = (entity(&game, "gate"), entity(&game, "floor"));

    game.world.despawn(gate);
    runs(&mut game, 2);

    assert_eq!(kept(&game, "ball", "now"), texts(&["floor"]));
    assert_eq!(kept(&game, "ball", "left"), []);

    game.world.entity_mut(floor).remove::<Solid>();
    runs(&mut game, 5);

    assert_eq!(kept(&game, "ball", "now"), []);
    assert_eq!(kept(&game, "ball", "left"), texts(&["floor"]));
    assert_eq!(kept(&game, "floor", "left"), texts(&["ball"]));
}

#[test]
fn more_than_a_list_holds_are_refused_and_who_is_gone_touches_nothing() {
    let asks = r#"
        let heard = [];

        fn each_frame(seconds) {
            heard = [];

            try { heard.push(touching(find("gate")).len); } catch (refused) { heard.push(`${refused}`); }
        }
    "#;
    let heap: String = (0..=MOST_IN_A_LIST)
        .map(|nth| {
            format!(
                "\n[entities.crate-{nth}]\nplace.at = [0.0, 1.0, 0.0]\nsolid.passes = \"crates\"\nsolid.layer = \"crates\"\nbody = {{ gravity = 0.0 }}\n"
            )
        })
        .collect();

    let mut game = begun(asks, &[A_GATE, &heap]);

    runs(&mut game, 3);

    let told = format!("{:?}", kept(&game, "gate", "heard"));

    assert!(told.contains("things touched at once"), "{told}");
}

#[test]
fn a_blow_in_a_flat_scene_is_told_in_its_plane_at_the_depth_of_who_hears_it() {
    let ground = A_FLOOR.replace("-0.5, 0.0]", "-0.5, 3.0]");
    let ball = A_BALL.replace("5.0, 0.0]", "5.0, -2.0]");

    let mut game = begun(HEARS_ALL, &["flat = {}\n", &ground, &ball]);

    runs(&mut game, 2 * A_SECOND);

    let (landed, bore) = (&blows(&game, "ball")[0], &blows(&game, "floor")[0]);

    assert!(landed.vector("at").distance(DVec3::new(0.0, 0.0, -2.0)) < 0.2);
    assert!(bore.vector("at").distance(DVec3::new(0.0, 0.0, 3.0)) < 0.2);
    assert!(landed.vector("facing").distance(DVec3::Y) < 1e-3);
    assert!(landed.number("speed") > 8.0);
}

#[test]
fn whenever_a_game_is_saved_as_a_ball_falls_it_hears_of_all_it_meets_once() {
    let (mut game, began) = come_back(None);
    let mut ran = 0;

    for frames in (24..72).step_by(3) {
        runs(&mut game, frames - ran);
        ran = frames;

        let save = saved(&mut game, &began);
        let remaining = (2 * A_SECOND - frames) + 30;

        for first in [A_SIXTIETH, A_SIXTIETH / 4] {
            let (mut back, _) = come_back(Some(&save));

            back.advance(first);
            runs(&mut back, remaining);

            for (who, met) in [("ball", ["gate", "floor"].as_slice()), ("floor", &["ball"])] {
                let heard: Vec<Said> = blows(&back, who)
                    .iter()
                    .map(|blow| blow.0["other"].clone())
                    .collect();

                assert_eq!(heard, texts(met), "{who} saved after {frames}");
                assert_eq!(kept(&back, who, "left"), [], "{who} saved after {frames}");
            }
        }
    }
}

#[test]
fn what_no_longer_touches_as_a_save_is_loaded_has_let_go() {
    let (mut game, began) = come_back(None);

    runs(&mut game, 2 * A_SECOND);

    let save = saved(&mut game, &began);
    let (mut back, _) = come_back(Some(&save));
    let gate = entity(&back, "gate");

    back.world.get_mut::<Place>(gate).expect("a place").at[0] = 9.0;
    runs(&mut back, 5);

    assert_eq!(kept(&back, "ball", "left"), texts(&["gate"]));
    assert_eq!(kept(&back, "gate", "left"), texts(&["ball"]));
    assert_eq!(kept(&back, "ball", "heard").len(), 2);
}
