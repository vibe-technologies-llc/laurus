use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use laurus_platform::{Event, PadButton, PadId, Press};
use laurus_scene::{Id, Known, Place};
use laurus_script::{Faults, Said, script_keeps_the};

use super::{HowItStands, Wish};
use crate::{
    course::Kept,
    game::{Bound, Game, Seat},
    regions::{Following, LooksFrom, Most, Regions, Room, with_the_regions},
    saves::Saved,
    scenario::Scenario,
    stage::Folders,
};

const A_SIXTIETH: Duration = Duration::from_nanos(16_666_667);
const COMES_WITHIN: Duration = Duration::from_secs(30);
const A_WHILE: usize = 30;

const BRINGS: f64 = 1.0;
const LETS_GO: f64 = 2.0;
const LEAVES: f64 = 3.0;

const DRIVER: &str = r#"
let stands = "";
let refused = "";

fn each_frame(seconds) {
    let village = find("village");
    let asked = me.place.at.x;

    me.place.at.x = 0.0;

    if asked == 1.0 { village.bring_in_region(); }
    if asked == 2.0 { village.let_region_go(); }
    if asked == 3.0 { village.leave_region_to_nearness(); }

    stands = village.region_state();

    try { find("eyes").bring_in_region(); } catch (why) { refused = why; }
}
"#;

const HEARS: &str = r#"
let heard = [];

fn told(what, with_it) {
    heard.push(what);
}
"#;

const WRITES_DOWN: &str = r#"
let heard = 0;

fn told(what, with_it) {
    if what == "goes" {
        heard += 1;
        me.place.at.y = 7.0;
    }
}
"#;

const VILLAGE: &str = r#"
laurus = "scene"
version = 1

[entities.crate]
place.at = [1.0, 0.0, 0.0]
model.file = "models/crate.glb"

[entities.mill]
place.at = [2.0, 0.0, 0.0]
script.file = "scripts/mill.rhai"

[entities.yard]
from = "yard.toml"
place.at = [5.0, 0.0, 0.0]
region.comes = "asked"
"#;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.hen]
place.at = [0.5, 0.0, 0.0]
"#;

const TWO_AT_ONE_SCREEN: &str = r#"
[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [2000.0, 1.0, 50.0]

[entities.second]
place.at = [500.0, 0.02, 0.0]
walker = {}
person = { player = 2, is_played = false }
"#;

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(comes: &str, away: f64) -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-summoned-{}-{}",
            process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));
        let scene = format!(
            r#"
laurus = "scene"
version = 1

[entities.eyes]
place.at = [0.0, 2.0, 0.0]
view = {{}}

[entities.driver]
place = {{}}
script.file = "scripts/driver.rhai"

[entities.village]
from = "village.toml"
place.at = [{away:?}, 0.0, 0.0]
region.reach = 50.0
region.comes = "{comes}"
script.file = "scripts/village.rhai"
"#
        );

        fs::create_dir_all(folder.join("scripts")).expect("a scratch folder");

        for (file, text) in [
            ("scene.toml", scene.as_str()),
            ("village.toml", VILLAGE),
            ("yard.toml", YARD),
            ("scripts/driver.rhai", DRIVER),
            ("scripts/village.rhai", HEARS),
            ("scripts/mill.rhai", WRITES_DOWN),
        ] {
            fs::write(folder.join(file), text).expect("a file");
        }

        Self(folder)
    }

    fn with_two_players() -> Self {
        let scratch = Self::new("near", 500.0);
        let mut scene = fs::read_to_string(scratch.scene()).expect("the scene");

        scene.push_str(TWO_AT_ONE_SCREEN);
        fs::write(scratch.scene(), scene).expect("the scene");
        scratch
    }

    fn scene(&self) -> PathBuf {
        self.0.join("scene.toml")
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.join("sources"),
            library: self.0.join("library"),
            settings: self.0.join("settings"),
            saves: self.0.join("saves"),
            upscalers: self.0.join("upscalers"),
            packs: self.0.join("packs"),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

struct Played {
    scenario: Scenario,
    room: Most,
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

impl Played {
    fn of(scratch: &Scratch) -> Self {
        let scenario =
            Scenario::open(&scratch.scene(), &scratch.folders(), Game::default()).expect("a scene");

        Self {
            scenario,
            room: Most::Any,
        }
    }

    fn entity(&self, text: &str) -> Option<Entity> {
        self.scenario
            .game
            .world
            .resource::<Known>()
            .entity(&id(text))
    }

    fn is_there(&self, text: &str) -> bool {
        self.entity(text).is_some()
    }

    fn up(&self, text: &str) -> f64 {
        let entity = self.entity(text).expect("it is there");

        self.scenario
            .game
            .world
            .get::<Place>(entity)
            .expect("a place")
            .at[1]
    }

    fn frame(&mut self) {
        self.scenario.advance(A_SIXTIETH, &[]);

        let room = Room {
            most: self.room,
            weighs: &|_| 100,
        };

        with_the_regions(&mut self.scenario.game.world, |regions, world| {
            regions.follow(
                world,
                &Following {
                    missing: &Default::default(),
                    passed: A_SIXTIETH,
                    room,
                },
            );
        });

        let faults = &self.scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn frames(&mut self) {
        for _ in 0..A_WHILE {
            self.frame();
            sleep(Duration::from_millis(1));
        }
    }

    fn until(&mut self, holds: impl Fn(&Self) -> bool) -> bool {
        let began = Instant::now();

        while !holds(self) && began.elapsed() < COMES_WITHIN {
            self.frame();
            sleep(Duration::from_millis(1));
        }

        holds(self)
    }

    fn second_joins(&mut self) {
        let controls = &mut self.scenario.game.world.resource_mut::<Bound>().0;

        controls.first_keeps_to_the_keyboard(true);

        for press in [Press::Pressed, Press::Released] {
            let tap = Event::PadButton {
                pad: PadId(1),
                button: PadButton::Back,
                press,
            };

            self.scenario
                .game
                .world
                .resource_mut::<Bound>()
                .0
                .hear(&tap);
            self.frame();
        }
    }

    fn sets_down(&mut self, text: &str, across: f64) {
        let entity = self.entity(text).expect("it is there");

        self.scenario
            .game
            .world
            .get_mut::<Place>(entity)
            .expect("a place")
            .at = [across, 0.02, 0.0];
    }

    fn asks(&mut self, what: f64) {
        let driver = self.entity("driver").expect("a driver");

        self.scenario
            .game
            .world
            .get_mut::<Place>(driver)
            .expect("a place")
            .at[0] = what;
        self.frame();
    }

    fn keeps(&self, of: &str, name: &str) -> Said {
        let entity = self.entity(of).expect("it is there");

        script_keeps_the(&self.scenario.game.world, entity, name).expect("it is kept")
    }

    fn stands(&mut self) -> String {
        self.frame();

        match self.keeps("driver", "stands") {
            Said::Text(text) => text,
            other => panic!("{other:?}"),
        }
    }

    fn heard(&self) -> Vec<String> {
        match self.keeps("village", "heard") {
            Said::List(words) => words
                .into_iter()
                .map(|word| match word {
                    Said::Text(text) => text,
                    other => panic!("{other:?}"),
                })
                .collect(),
            other => panic!("{other:?}"),
        }
    }

    fn is_away(&mut self) -> bool {
        self.until(|played| !played.is_there("village/crate") && !played.is_there("village/mill"))
    }

    fn how(&self, region: &str) -> HowItStands {
        let world = &self.scenario.game.world;

        world
            .resource::<Regions>()
            .how_it_stands(&id(region), world)
    }

    fn has_come(&mut self) -> bool {
        self.until(|played| played.how("village") == HowItStands::Here)
    }
}

#[test]
fn a_region_that_waits_for_a_script_is_brought_by_nothing_else_and_goes_once_let_go() {
    let scratch = Scratch::new("asked", 10.0);
    let mut played = Played::of(&scratch);

    played.frames();

    assert!(!played.is_there("village/crate"));
    assert_eq!(played.stands(), "away");

    played.asks(BRINGS);

    assert_eq!(played.stands(), "coming");
    assert!(played.has_come());

    played.asks(BRINGS);
    played.frames();

    assert_eq!(played.heard(), ["came"]);
    assert_eq!(played.stands(), "here");

    played.asks(LETS_GO);
    played.asks(LETS_GO);

    assert!(played.is_away());
    assert_eq!(played.stands(), "away");
    assert_eq!(played.heard(), ["came", "goes"]);
}

#[test]
fn one_by_nearness_that_a_script_brought_stays_until_it_is_left_to_nearness() {
    let scratch = Scratch::new("near", 900.0);
    let mut played = Played::of(&scratch);

    played.frames();

    assert_eq!(played.stands(), "away");

    played.asks(BRINGS);

    assert!(played.has_come());

    played.frames();

    assert_eq!(played.stands(), "here");

    played.asks(LEAVES);

    assert!(played.is_away());
    assert_eq!(played.stands(), "away");
}

#[test]
fn one_a_script_let_go_does_not_come_back_by_nearness_until_the_script_says_so() {
    let scratch = Scratch::new("near", 10.0);
    let mut played = Played::of(&scratch);

    assert!(played.has_come());

    played.asks(LETS_GO);

    assert!(played.is_away());

    played.frames();

    assert!(!played.is_there("village/crate"));
    assert_eq!(played.stands(), "away");

    played.asks(LEAVES);

    assert!(played.has_come());
}

#[test]
fn one_let_go_while_it_is_coming_never_stands() {
    let scratch = Scratch::new("asked", 10.0);
    let mut played = Played::of(&scratch);

    played.asks(BRINGS);
    played.asks(LETS_GO);
    played.frames();

    assert!(!played.is_there("village/crate"));
    assert_eq!(played.stands(), "away");
    assert!(played.heard().is_empty());
}

#[test]
fn the_word_that_it_goes_cannot_hold_it_back_and_what_is_written_then_is_kept() {
    let scratch = Scratch::new("asked", 10.0);
    let mut played = Played::of(&scratch);

    played.asks(BRINGS);

    assert!(played.has_come());

    played.asks(LETS_GO);

    assert_eq!(played.how("village"), HowItStands::Going);
    assert!(played.is_there("village/mill"));

    played.asks(BRINGS);

    assert!(played.until(|played| played.heard() == ["came", "goes", "came"]));
    assert_eq!(played.up("village/mill"), 7.0);
    assert_eq!(played.keeps("village/mill", "heard"), Said::Count(1));
}

#[test]
fn an_inner_region_goes_with_its_outer_and_comes_back_with_what_a_script_asked_of_it() {
    let scratch = Scratch::new("asked", 10.0);
    let mut played = Played::of(&scratch);

    played.asks(BRINGS);

    assert!(played.has_come());

    played.frames();

    assert!(!played.is_there("village/yard/hen"));

    with_the_regions(&mut played.scenario.game.world, |regions, _| {
        regions.is_asked(id("village/yard"), Some(Wish::Brought));
    });

    assert!(played.until(|played| played.is_there("village/yard/hen")));

    played.asks(LETS_GO);

    assert!(played.is_away());
    assert!(!played.is_there("village/yard/hen"));

    played.asks(BRINGS);

    assert!(played.until(|played| played.is_there("village/yard/hen")));
}

#[test]
fn one_asked_for_that_has_no_room_waits_until_there_is() {
    let scratch = Scratch::new("asked", 900.0);
    let mut played = Played::of(&scratch);

    played.room = Most::Told(0);
    played.asks(BRINGS);

    assert!(played.until(|played| played.heard() == ["came", "goes"]));
    assert!(played.is_away());

    played.frames();

    assert_eq!(played.stands(), "coming");
    assert_eq!(played.heard(), ["came", "goes"]);

    played.room = Most::Any;

    assert!(played.has_come());
}

#[test]
fn one_that_holds_who_is_watched_stays_whatever_is_asked_and_is_there_after_a_load() {
    let scratch = Scratch::new("near", 10.0);
    let mut played = Played::of(&scratch);

    assert!(played.has_come());

    let [eyes, village] = ["eyes", "village"].map(|text| played.entity(text).expect("it is there"));

    played
        .scenario
        .game
        .world
        .entity_mut(eyes)
        .insert(ChildOf(village));
    played.scenario.game.world.resource_mut::<Seat>().watches = Some(eyes);
    played.asks(LETS_GO);
    played.frames();

    assert_eq!(played.stands(), "here");
    assert_eq!(played.heard(), ["came"]);

    let save = scratch.0.join("within.toml");

    played
        .scenario
        .taken("scene.toml", &Kept::default())
        .written_to(&save)
        .expect("a save");

    let game = Game::default();
    let saved = Saved::read(&save, game.registry(), game.world.resource()).expect("a save");

    let scenario = Scenario::open_undrawn(&scratch.scene(), &scratch.folders(), Some(saved), game)
        .expect("it comes back");
    let mut again = Played {
        scenario,
        room: Most::Any,
    };

    again.frames();

    assert!(again.is_there("eyes"));
    assert!(again.is_there("village/crate"));
}

#[test]
fn asking_of_what_is_no_region_is_refused() {
    let scratch = Scratch::new("near", 900.0);
    let mut played = Played::of(&scratch);

    played.frame();

    let Said::Text(why) = played.keeps("driver", "refused") else {
        panic!("a reason");
    };

    assert!(why.contains("it has no region"), "{why}");
}

#[test]
fn a_save_keeps_what_was_asked_of_each_region_and_a_load_brings_the_same() {
    for (comes, away, asked, is_here) in [
        ("asked", 10.0, BRINGS, true),
        ("near", 10.0, LETS_GO, false),
    ] {
        let scratch = Scratch::new(comes, away);
        let mut played = Played::of(&scratch);

        played.frames();
        played.asks(asked);

        let save = scratch.0.join("midway.toml");

        played
            .scenario
            .taken("scene.toml", &Kept::default())
            .written_to(&save)
            .expect("a save");

        let game = Game::default();
        let saved = Saved::read(&save, game.registry(), game.world.resource()).expect("a save");

        assert_eq!(saved.asked_of_regions().len(), 1);

        let scenario =
            Scenario::open_undrawn(&scratch.scene(), &scratch.folders(), Some(saved), game)
                .expect("it comes back");
        let mut again = Played {
            scenario,
            room: Most::Any,
        };

        again.frames();

        assert_eq!(again.is_there("village/crate"), is_here, "{comes}");
    }
}

#[test]
fn a_save_that_says_nothing_of_regions_asks_nothing_of_them() {
    let game = Game::default();
    let saved = Saved::understood(
        "laurus = \"save\"\nversion = 1\nscene = \"a.toml\"\n[changes]\n",
        game.registry(),
    )
    .expect("a save");

    assert!(saved.asked_of_regions().is_empty());
}

#[test]
fn a_region_a_script_brought_is_not_shut_out_by_where_one_looks_from() {
    let scratch = Scratch::new("asked", 10.0);
    let mut played = Played::of(&scratch);

    played.asks(BRINGS);

    assert!(played.has_come());

    played
        .scenario
        .game
        .world
        .insert_resource(LooksFrom::Here(glam::DVec3::new(9_000.0, 0.0, 0.0)));
    played.frames();

    assert!(played.is_there("village/crate"));
}

#[test]
fn a_region_comes_for_the_second_player_far_from_the_first_and_goes_once_they_leave() {
    let scratch = Scratch::with_two_players();
    let mut played = Played::of(&scratch);

    played.frames();

    assert!(!played.is_there("village/crate"));

    played.second_joins();

    assert!(played.has_come());

    played.frames();

    assert_eq!(played.stands(), "here");

    played.sets_down("second", 0.0);

    assert!(played.is_away());
}

#[test]
fn a_region_that_holds_the_second_player_stays_whatever_is_asked() {
    let scratch = Scratch::with_two_players();
    let mut played = Played::of(&scratch);

    played.second_joins();

    assert!(played.has_come());

    let [second, village] =
        ["second", "village"].map(|text| played.entity(text).expect("it is there"));

    played
        .scenario
        .game
        .world
        .entity_mut(second)
        .insert(ChildOf(village));
    played.sets_down("second", 0.0);
    played.asks(LETS_GO);
    played.frames();

    assert_eq!(played.stands(), "here");
    assert!(played.is_there("second"));

    played
        .scenario
        .game
        .world
        .entity_mut(second)
        .remove::<ChildOf>();

    assert!(played.is_away());
}
