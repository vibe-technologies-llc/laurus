use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    thread::sleep,
    time::Duration,
};

use laurus_net::Key;
use laurus_scene::{Id, Scene, Value};
use laurus_script::{Faults, Scripts};

use super::{Sets, SharedNow, SharedValueFiles, SharedValues, as_shared_in};
use crate::{
    game::Game,
    net::{Net, Role},
    project::Opened,
    roots::Roots,
    watch::Watcher,
};

const VALUES: &str = r#"laurus = "values"
version = 1

[values.rain]
is = "number"
usual = 0.25
least = 0.0
most = 1.0
lights = false

[values.team]
is = "colour"
usual = [0.8, 0.1, 0.05]

[values.isNight]
is = "switch"
"#;
const PROJECT: &str = r#"laurus = "project"
version = 1
name = "Weathered"
values = "values.toml"
"#;
const RAINS: &str = r#"laurus = "scene"
version = 1

[entities.rains]
sets = { value = "rain", number = 0.5 }

[entities.also]
sets = { value = "rain", number = 0.9 }

[entities.other]
sets = { value = "nothing", number = 0.9 }

[entities.script]
script.file = "a.rhai"

[entities.arrival]
cutscene = { plays = true }

[entities.pours]
parent = "arrival"
lane = { of = "rains", sets = "sets.number", keys = "1 0.5\n3 0.75" }
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-shared-{named}-{}", process::id()));
        let scratch = Self(folder);

        fs::create_dir_all(&scratch.0).expect("a folder");
        scratch.writes("project.toml", PROJECT);
        scratch.writes("values.toml", VALUES);

        scratch
    }

    fn writes(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).expect("a file");
    }

    fn roots(&self) -> Roots {
        let opened = Opened::at(&self.0).ok();

        Roots::of(&self.0.join("scene.toml"), opened.as_ref(), Path::new(""))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn played(scene: &str, script: &str, values: &SharedValues) -> Game {
    let mut game = Game::default();

    game.world.insert_resource(values.clone());
    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", script)
        .expect("a script");

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn value(game: &mut Game, name: &str) -> Option<Value> {
    SharedNow::of(&mut game.world).get(name)
}

fn faults(game: &Game) -> Vec<String> {
    game.world
        .resource::<Faults>()
        .0
        .iter()
        .map(|fault| format!("{fault:?}"))
        .collect()
}

#[test]
fn a_value_is_as_the_project_has_it_until_something_sets_it_and_again_once_that_is_gone() {
    let scratch = Scratch::new("set");
    let values = SharedValues::of(&scratch.roots());

    let mut game = played(RAINS, "", &values);
    let mut without = played("laurus = \"scene\"\nversion = 1\n", "", &values);

    let by_the_first = value(&mut game, "rain");

    let who = super::who_sets(&mut game.world)["rain"];

    game.world.get_mut::<Sets>(who).expect("it sets one").number = 4.0;

    let held = value(&mut game, "rain");

    game.world.despawn(who);

    assert_eq!(value(&mut without, "rain"), Some(Value::Number(0.25)));
    assert_eq!(value(&mut without, "gone"), None);
    assert_eq!(by_the_first, Some(Value::Number(0.9)));
    assert_eq!(held, Some(Value::Number(1.0)));
    assert_eq!(value(&mut game, "rain"), Some(Value::Number(0.5)));
    assert_eq!(value(&mut game, "nothing"), None);
}

#[test]
fn a_script_asks_for_a_value_and_sets_it_on_one_entity_and_is_refused_what_there_is_not() {
    let scratch = Scratch::new("scripted");
    let values = SharedValues::of(&scratch.roots());

    let mut game = played(
        "laurus = \"scene\"\nversion = 1\n[entities.script]\nscript.file = \"a.rhai\"\n",
        r#"
fn refuses(name, to) {
    let is_refused = false;

    try { set_shared_value(name, to); } catch (refused) { is_refused = true; }

    is_refused
}

fn begins() {
    if shared_value("rain") != 0.25 { throw "another value"; }
    if shared_value("gone") != () { throw "a value there is not"; }

    let by = set_shared_value("rain", 7);

    if set_shared_value("rain", 0.75) != by { throw "a second entity"; }

    set_shared_value("team", vec(0.0, 0.5, 1.0));
    set_shared_value("isNight", true);

    if !refuses("gone", 1.0) || !refuses("rain", true) || !refuses("team", 1.0) { throw "taken"; }
    if shared_value("rain") != 0.75 { throw "not set"; }
}
"#,
        &values,
    );

    game.advance(Duration::ZERO);

    assert_eq!(faults(&game), Vec::<String>::new());
    assert_eq!(value(&mut game, "rain"), Some(Value::Number(0.75)));
    assert_eq!(
        value(&mut game, "team"),
        Some(Value::Three([0.0, 0.5, 1.0]))
    );
    assert_eq!(value(&mut game, "isNight"), Some(Value::Flag(true)));
    assert_eq!(
        super::who_sets(&mut game.world)
            .values()
            .map(|entity| game.world.get::<Id>(*entity).map(Id::as_str))
            .collect::<Vec<_>>(),
        [
            Some("shared-isnight"),
            Some("shared-rain"),
            Some("shared-team")
        ]
    );
}

#[test]
fn a_lane_leads_a_value_to_the_same_at_every_frame_rate() {
    let scratch = Scratch::new("led");
    let values = SharedValues::of(&scratch.roots());
    let alone = RAINS.replace("sets = { value = \"rain\", number = 0.9 }", "place = {}");

    for rate in [30_u32, 60, 144] {
        let mut game = played(&alone, "", &values);

        for _ in 0..rate * 2 {
            game.advance(Duration::from_secs(1) / rate);
        }

        let Some(Value::Number(halfway)) = value(&mut game, "rain") else {
            panic!("no number");
        };

        for _ in 0..rate * 2 {
            game.advance(Duration::from_secs(1) / rate);
        }

        assert!(
            (halfway - 0.625).abs() < 0.005,
            "{halfway} at {rate} a second"
        );

        let Some(Value::Number(at_its_end)) = value(&mut game, "rain") else {
            panic!("no number");
        };

        assert!((at_its_end - 0.75).abs() < 1e-6, "{at_its_end}");
    }
}

#[test]
fn who_joined_is_told_the_values_a_host_sets_and_keeps_to_its_own_where_it_sets_none() {
    let scratch = Scratch::new("told");
    let values = SharedValues::of(&scratch.roots());

    let mut host = played(
        "laurus = \"scene\"\nversion = 1\n[entities.script]\nscript.file = \"a.rhai\"\n",
        "fn begins() { set_shared_value(\"rain\", 0.875); }",
        &values,
    );
    let mut client = played("laurus = \"scene\"\nversion = 1\n", "", &values);

    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let port = hosting.address().expect("an address").port();
    let joining = Net::of(
        Role::Joins {
            at: ([127, 0, 0, 1], port).into(),
            expects: None,
        },
        Key::new().expect("a key"),
    )
    .expect("joining");

    host.world.insert_resource(hosting);
    client.world.insert_resource(joining);

    let is_told = (0..500).any(|_| {
        host.advance(Duration::from_millis(16));
        client.advance(Duration::from_millis(16));
        sleep(Duration::from_millis(1));

        value(&mut client, "rain") == Some(Value::Number(0.875))
    });

    assert!(is_told);
    assert_eq!(value(&mut client, "isNight"), Some(Value::Flag(false)));
}

#[test]
fn values_written_again_are_read_again_and_ones_that_make_no_sense_stay_as_they_were() {
    let scratch = Scratch::new("written");
    let watcher = Watcher::within(scratch.roots());

    let mut files = SharedValueFiles::within(scratch.roots(), &watcher);

    let usual = |files: &SharedValueFiles| {
        files
            .values()
            .get("rain")
            .map(|shared| shared.is.usual())
            .expect("rain")
    };
    let mut goes_on_until = |to: f64| {
        (0..200).any(|_| {
            sleep(Duration::from_millis(20));
            files.follows_its_files();

            usual(&files) == Value::Number(to)
        })
    };

    scratch.writes("values.toml", &VALUES.replace("0.25", "0.5"));

    let is_read_again = goes_on_until(0.5);

    scratch.writes("values.toml", "laurus = \"values\"\nversion = 1\nrain = 3");
    sleep(Duration::from_secs(1));
    files.follows_its_files();

    let as_it_was = usual(&files);
    let draft = laurus_scene::SharedFile::read(&VALUES.replace("0.25", "0.125")).expect("values");

    files.drafts("values.toml", Some(draft));

    assert!(is_read_again);
    assert_eq!(as_it_was, Value::Number(0.5));
    assert_eq!(usual(&files), Value::Number(0.125));
}

#[test]
fn what_a_pack_brings_goes_by_its_name_and_is_meant_by_what_lies_in_it() {
    let scratch = Scratch::new("packed");
    let under = scratch.0.join("packs/forest");

    fs::create_dir_all(&under).expect("a folder");
    scratch.writes("project.toml", &format!("{PROJECT}packs = [\"forest\"]\n"));
    fs::write(
        under.join("pack.toml"),
        "laurus = \"pack\"\nversion = 1\nname = \"Forest\"\nvalues = \"own.toml\"\n",
    )
    .expect("a manifest");
    fs::write(under.join("own.toml"), VALUES.replace("0.25", "1.0")).expect("values");

    let values = SharedValues::of(&scratch.roots());
    let usual = |name: &str| values.get(name).map(|shared| shared.is.usual());

    assert_eq!(usual("rain"), Some(Value::Number(0.25)));
    assert_eq!(usual("forest/rain"), Some(Value::Number(1.0)));
    assert_eq!(as_shared_in("looks/moss.slang", "rain"), "rain");
    assert_eq!(
        as_shared_in("packs/forest/looks/moss.slang", "rain"),
        "forest/rain"
    );
    assert_eq!(
        as_shared_in("packs/forest/looks/moss.slang", "sea/rain"),
        "sea/rain"
    );
    assert_eq!(
        as_shared_in("looks/moss.slang", "forest/rain"),
        "forest/rain"
    );
}
