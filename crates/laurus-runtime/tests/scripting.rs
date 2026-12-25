use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_render::Area;
use laurus_runtime::{
    Bound, Event, Game, Kept, Key, PrefabFiles, Press, Saves, Scenario, Size, Stage, Validation,
    Wish, without_a_window,
};
use laurus_scene::{Id, Known, Lamp, Place};

use crate::{gpu_is_skipped, staging::Scratch};

const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.cart]
script = { file = "scripts/cart.rhai", speed = 3.0 }

[entities.ghost]
script.file = "scripts/nowhere.rhai"

[entities.thief]
script.file = "../scene.toml"
"#;

const GOES: &str =
    "let speed = 1.0; fn each_frame(seconds) { me.place = #{ at: vec(speed, 0, 0) }; }";

fn cart(stage: &Stage) -> Option<f64> {
    let world = &stage.game.world;
    let cart = world.resource::<Known>().entity(&Id::new("cart")?)?;

    Some(world.get::<Place>(cart)?.at[0])
}

#[test]
fn a_script_beside_its_scene_is_run_and_taken_up_again_when_it_is_written_to() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let script = scratch.path("scripts/cart.rhai");

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");
    fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");
    fs::write(&script, GOES).expect("a script");

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    assert_eq!(cart(&stage), Some(3.0));

    let mut until = |wanted: f64| {
        let began = Instant::now();

        while cart(&stage) != Some(wanted) && began.elapsed() < Duration::from_secs(10) {
            sleep(Duration::from_millis(20));
            stage.advance(Duration::from_millis(20));
        }

        cart(&stage)
    };

    fs::write(&script, "this is no script").expect("a script");
    sleep(Duration::from_millis(700));
    fs::write(&script, GOES.replace("vec(speed", "vec(speed * 2.0")).expect("a script");

    assert_eq!(until(6.0), Some(6.0));
}

const FIRST: &str = r#"
laurus = "scene"
version = 1

[entities.cart]
script.file = "scripts/first.rhai"
"#;

const FIRST_GOES: &str = r#"
fn each_frame(seconds) {
    me.place = #{ at: vec(seconds_since_the_start(), 0, 0) };

    if seconds_since_the_start() > 0.5 {
        keep("crowns", 3);
        start_over();
    }
}
"#;

#[test]
fn a_scene_started_over_is_as_it_began_and_so_is_what_was_kept() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");
    fs::write(scratch.path("scene.toml"), FIRST).expect("a scene");
    fs::write(scratch.path("scripts/first.rhai"), FIRST_GOES).expect("a script");

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_millis(600));

    let gone = cart(&stage).expect("a cart");

    assert!(gone > 0.5, "{gone}");
    assert_eq!(stage.take_wishes().first(), Some(&Wish::StartOver));

    stage.start_over(Game::default()).expect("it starts over");

    assert_eq!(cart(&stage), Some(0.0));
    assert_eq!(*stage.game.world.resource::<Kept>(), Kept::default());
    assert_eq!(stage.take_wishes(), []);
}

const WITH_A_BALL: &str = r#"
laurus = "scene"
version = 1

[entities.ball]
place.at = [0.0, 1000.0, 0.0]
solid.shape = "ball"
body = {}

[entities.crate]
place.at = [4.0, 0.0, 0.0]

[entities.keeper]
script.file = "scripts/keeper.rhai"
"#;

const KEEPS: &str = r#"
let seen = 0;
let lights = [];
let said = "";
let came_back = 0;

fn begins() { asks("more", "KeyM"); asks("steer", "KeyA", "KeyD"); asks("look", "Pointer"); }
fn comes_back() { came_back += 1; }

fn each_frame(seconds) {
    seen += 1;

    if seen == 10 {
        let light = make();

        light.lamp = #{ lumens: 70 };
        light.place.at = vec(random(), 2, 3);
        lights.push(light);
        remove(find("crate"));
        keep("lights", 1);
        after(1.0, "late");
        save("halfway");
    }

    if lights.len() > 0 { lights[0].place.at.x += 0.5; }

    let mark = #{ at: vec(seen, came_back, lights.len()) };

    if said == "late" { mark.at.x += 1000; }

    me.place = mark;
}

fn told(what, with_it) {
    if what == "late" { said = what; }
    if what == "saved" && with_it == "halfway" { keep("told", true); }
}
"#;

fn place_of(stage: &Stage, id: &str) -> Option<[f64; 3]> {
    let world = &stage.game.world;
    let entity = world.resource::<Known>().entity(&Id::new(id)?)?;

    Some(world.get::<Place>(entity)?.at)
}

#[test]
fn a_game_that_comes_back_goes_on_as_the_one_that_was_saved_did() {
    const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");
    fs::write(scratch.path("scene.toml"), WITH_A_BALL).expect("a scene");
    fs::write(scratch.path("scripts/keeper.rhai"), KEEPS).expect("a script");

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let open = || {
        Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene")
    };
    let goes_on = |stage: &mut Stage, frames: usize| {
        for _ in 0..frames {
            stage.advance(FRAME);
        }
    };
    let seen = |stage: &Stage| ["ball", "crate", "keeper", "made-1"].map(|id| place_of(stage, id));

    let mut stage = open();

    goes_on(&mut stage, 9);

    let wishes = stage.take_wishes();
    let [Wish::Save { slot, by, .. }] = wishes.as_slice() else {
        panic!("{wishes:?}");
    };

    stage.save(slot, Some(*by)).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let halfway = seen(&stage);

    goes_on(&mut stage, 70);

    let further = seen(&stage);

    assert_eq!(halfway[1], None);
    assert!(halfway[3].is_some());
    assert_eq!(further[2], Some([1080.0, 0.0, 1.0]));

    let mut again = open();

    again.load(slot, Game::default()).expect("it comes back");

    let controls = &again.game.world.resource::<Bound>().0;

    assert!(
        controls
            .context("scripted")
            .is_some_and(|context| context.reads("more").is_some())
    );

    for line in [
        "\nsteer = { less = [\"KeyA\"], more = [\"KeyD\"] }",
        "\nlook = { pointer = 1.0 }",
    ] {
        assert!(controls.written().contains(line), "{}", controls.written());
    }

    goes_on(&mut again, 69);

    let [ball, crated, keeper, light] = seen(&again);
    let near = |one: Option<[f64; 3]>, other: Option<[f64; 3]>| {
        let (Some(one), Some(other)) = (one, other) else {
            return false;
        };

        one.iter()
            .zip(other)
            .all(|(one, other)| (one - other).abs() < 0.5)
    };

    assert_eq!(crated, None);
    assert_eq!(keeper, Some([1080.0, 1.0, 1.0]));
    assert_eq!(light, further[3]);
    assert!(near(ball, further[0]), "{ball:?} {:?}", further[0]);

    let names: Vec<String> = again
        .game
        .world
        .resource::<Saves>()
        .all()
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    assert_eq!(names, ["halfway"]);
}

#[test]
fn a_save_that_makes_no_sense_is_refused_and_the_game_goes_on() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let folders = scratch.folders();

    fs::write(
        scratch.path("scene.toml"),
        WITH_A_BALL.replace("script.file", "name"),
    )
    .expect("a scene");

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let slot = Id::new("one").expect("an id");

    let mut stage =
        Stage::open(&gpu, &scratch.path("scene.toml"), &folders, Game::default()).expect("a scene");

    stage.save(&slot, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let path = stage.game.world.resource::<Saves>().path(&slot);
    let good = fs::read_to_string(&path).expect("a save");

    assert!(path.starts_with(&folders.saves));

    for bad in [
        String::new(),
        good.replace("laurus = \"save\"", "laurus = \"scene\""),
        good.replace("version = 1", "version = 99"),
        good.replace("scene.toml", "../scene.toml"),
        good.replace("scene.toml", "gone.toml"),
        good.replace("[changes", "[changed"),
    ] {
        assert_ne!(bad, good);

        fs::write(&path, &bad).expect("a file");

        assert!(stage.load(&slot, Game::default()).is_err(), "{bad}");
        assert!(place_of(&stage, "ball").is_some());
    }

    let odd = good
        .replace("seconds = 0.0", "seconds = 1e19")
        .replace("steps = 0", "steps = -4")
        .replace("pace = 1.0", "pace = nan");

    fs::write(&path, odd).expect("a file");
    stage.load(&slot, Game::default()).expect("it comes back");
    stage.advance(Duration::from_millis(20));

    assert!(place_of(&stage, "ball").is_some());
}

const MOVING: &str = r#"
laurus = "scene"
version = 1

[entities.cart]
place.bearing = 10.0
script = { file = "scripts/cart.rhai", speed = 3.0 }

[entities.lantern]
from = "lantern.toml"
"#;

const LANTERN: &str = "laurus = \"scene\"\nversion = 1\n[entities.flame]\nlamp.lumens = 100.0\n";

#[test]
fn a_scene_and_a_prefab_written_again_are_followed_while_the_game_goes_on() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("scene.toml");

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");
    fs::write(&scene, MOVING).expect("a scene");
    fs::write(scratch.path("lantern.toml"), LANTERN).expect("a prefab");
    fs::write(
        scratch.path("scripts/cart.rhai"),
        "let speed = 1.0; fn begins() { me.place.at = vec(speed, 0, 0); }",
    )
    .expect("a script");

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let mut stage =
        Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a scene");

    let seen = |stage: &Stage| {
        let world = &stage.game.world;
        let known = |id: &str| world.resource::<Known>().entity(&Id::new(id)?);

        let cart = world.get::<Place>(known("cart")?)?;
        let lumens = known("lantern/flame")
            .and_then(|flame| world.get::<Lamp>(flame))
            .map(|lamp| lamp.lumens);

        Some((cart.at[0], cart.bearing, lumens))
    };
    let mut until = |wanted| {
        let began = Instant::now();

        while seen(&stage) != wanted && began.elapsed() < Duration::from_secs(10) {
            sleep(Duration::from_millis(20));
            stage.advance(Duration::from_millis(20));
        }

        seen(&stage)
    };

    let began = Some((3.0, 10.0, Some(100.0)));

    assert_eq!(until(began), began);

    fs::write(&scene, MOVING.replace("10.0", "20.0")).expect("a scene");

    let turned = Some((3.0, 20.0, Some(100.0)));

    assert_eq!(until(turned), turned);

    fs::write(&scene, "this is no scene").expect("a scene");
    fs::write(scratch.path("lantern.toml"), LANTERN.replace("100", "50")).expect("a prefab");
    sleep(Duration::from_secs(1));

    assert_eq!(until(turned), turned);

    fs::write(&scene, MOVING.replace("10.0", "30.0")).expect("a scene");

    let both = Some((3.0, 30.0, Some(50.0)));

    assert_eq!(until(both), both);
}

const WEARING: &str = r#"
laurus = "scene"
version = 1

[entities.look]
from = "looks.toml"

[entities.title]
wears.style = "look/large"
panel.stands = "top-left"

[entities.notice]
wears.style = "look/large"
panel = { stands = "bottom", high = 90.0 }
script.file = "grows.rhai"

[entities.eye]
view = {}
"#;

const LOOKS: &str = r#"
laurus = "scene"
version = 1

[entities.plain]
style = {}
panel.high = 60.0

[entities.large]
style.rests_on = "plain"
panel.wide = 300.0
"#;

const GROWS: &str = r#"
fn begins() { after(0.2, "grow"); }

fn told(what, with_it) {
    let look = find("look/large");

    look.panel.wide = 500.0;
}
"#;

#[test]
fn a_style_changed_by_a_script_or_written_again_is_followed_by_all_that_wear_it_while_played() {
    const SEEN_AT: Size = Size {
        width: 1920,
        height: 1080,
    };

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("scene.toml");

    fs::write(&scene, WEARING).expect("a scene");
    fs::write(scratch.path("looks.toml"), LOOKS).expect("a file of styles");
    fs::write(scratch.path("grows.rhai"), GROWS).expect("a script");

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let mut stage =
        Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a scene");

    let view = stage.view(None).expect("a view");

    let mut until = |wanted: [[f32; 2]; 2]| {
        let began = Instant::now();

        loop {
            stage.advance(Duration::from_millis(20));
            stage
                .lays_its_interface(Area::whole(SEEN_AT), &view)
                .expect("an interface");

            let seen = ["title", "notice"].map(|id| {
                stage
                    .panel_of(&Id::new(id).expect("an id"))
                    .map_or([0.0; 2], |panel| panel.size)
            });

            if seen == wanted || began.elapsed() > Duration::from_secs(10) {
                break seen;
            }

            sleep(Duration::from_millis(5));
        }
    };

    let as_written = [[300.0, 60.0], [300.0, 90.0]];
    let as_a_script_has_it = [[500.0, 60.0], [500.0, 90.0]];
    let as_written_again = [[500.0, 70.0], [500.0, 90.0]];

    assert_eq!(until(as_written), as_written);
    assert_eq!(until(as_a_script_has_it), as_a_script_has_it);

    fs::write(scratch.path("looks.toml"), LOOKS.replace("60.0", "70.0")).expect("a file of styles");

    assert_eq!(until(as_written_again), as_written_again);
}

#[test]
fn replaying_a_headless_session_reaches_the_expected_scene() {
    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("ride.toml");
    let cart = Id::new("cart").expect("an id");

    fs::write(
        &scene,
        r#"laurus = "scene"
version = 1
[entities.cart]
place.at = [1.0, 0.0, 0.0]
script.file = "ride.rhai"
"#,
    )
    .expect("a scene");
    fs::write(
        scratch.path("ride.rhai"),
        r#"
        fn begins() { asks("drive", "KeyJ"); }
        fn each_step(seconds) {
            if held("drive") { me.place.at += vec(1, 0, 0); }
        }
    "#,
    )
    .expect("a script");

    let open = || Scenario::open(&scene, &scratch.folders(), Game::default()).expect("a session");
    let mut played = open();

    let mut expected = played.snapshot();
    let key = |press| Event::Key {
        key: Key::KeyJ,
        press,
    };

    expected
        .entities
        .get_mut(&cart)
        .expect("a cart")
        .put(&Place {
            at: [4.0, 0.0, 0.0],
            ..Place::default()
        });

    played.game.record();
    played.advance(Duration::from_millis(17), &[key(Press::Pressed)]);
    played.advance(Duration::from_millis(34), &[]);
    played.advance(Duration::from_millis(17), &[key(Press::Released)]);

    let tape = played.game.recorded();
    let mut replayed = open();

    assert_ne!(replayed.snapshot(), expected);
    assert_eq!(played.snapshot(), expected);

    replayed.replay(&tape);

    assert_eq!(replayed.snapshot(), expected);
}

#[test]
fn what_is_edited_and_not_saved_is_played_and_the_file_stays_as_it_was() {
    let scratch = Scratch::with_a_scene();
    let post = Id::new("post").expect("an id");
    let lamp = Id::new("lantern/lamp").expect("an id");
    let text = "laurus = \"scene\"\nversion = 1\n[entities.post]\nplace.at = [1.0, 0.0, 0.0]\n[entities.lantern]\nfrom = \"lantern.toml\"\n";
    let path = scratch.path("scene.toml");

    fs::write(&path, text).expect("a scene");
    fs::write(
        scratch.path("lantern.toml"),
        "laurus = \"scene\"\nversion = 1\n[entities.lamp]\nplace.at = [0.0, 1.0, 0.0]\nscript.file = \"moves.rhai\"\n",
    )
    .expect("a prefab");
    fs::write(
        scratch.path("moves.rhai"),
        "fn begins() { let post = find(\"post\"); me.place.at = post.place.at; }",
    )
    .expect("a script");

    let folders = scratch.folders();
    let registry = Game::default().registry().clone();
    let mut prefabs = PrefabFiles::beside(&path, &folders);

    let mut edited = prefabs.opened(&path, &registry).expect("a scene");

    edited.entities.get_mut(&post).expect("a post").put(&Place {
        at: [6.0, 0.0, 0.0],
        ..Place::default()
    });

    let mut played =
        Scenario::of_what_is_edited(&path, &edited, &prefabs, &folders, Game::default())
            .expect("a session");

    played.advance(Duration::from_millis(17), &[]);

    let after = played.snapshot();

    assert_eq!(
        after.entities[&lamp].part::<Place>().expect("a place").at,
        [6.0, 0.0, 0.0]
    );
    assert_eq!(fs::read_to_string(&path).expect("the scene"), text);
}
