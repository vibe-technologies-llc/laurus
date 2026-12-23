use std::{
    collections::BTreeSet,
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_runtime::{Changed, Game, Stage};
use laurus_scene::{
    Clock, Id, Known, Lamp, Part, Place, Region, Scene, Unled, Whole, Written,
    ecs::hierarchy::ChildOf,
};
use laurus_script::{Halt, Onward};

use crate::{
    gpu_is_skipped,
    regions::{FAR, NEAR, is_there, land, moves, place_of, until},
    staging::{Scratch, gpu},
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);

const YARD: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 100.0

[entities.eye]
view = {}
place.at = [0.0, 2.0, 10.0]

[entities.lamp]
place.at = [3.0, 2.0, 0.0]
lamp = { lumens = 100.0, kelvin = 3000.0 }

[entities.crate]
place.at = [0.0, 100.0, 0.0]
solid = { size = [1.0, 1.0, 1.0], density = 100.0 }
body = {}

[entities.lift]
place.at = [-5.0, 0.0, 0.0]
script = { file = "lift.rhai", pace = 1.0 }
"#;

const LIFT: &str = r#"
let pace = 1.0;
let came = 0;

fn begins() { came = 1; }

fn each_step(seconds) {
    me.place.at.y = me.place.at.y + pace * seconds;
}
"#;

struct Edited {
    scene: Scene,
    stage: Stage,
    _scratch: Scratch,
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn yard(text: &str) -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), text).expect("a scene");
    fs::write(scratch.path("lift.rhai"), LIFT).expect("a script");

    scratch
}

impl Edited {
    fn of(scratch: Scratch) -> Self {
        let stage = Stage::open_to_edit(
            &gpu(),
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a stage");

        Self {
            scene: stage.written().expect("it is edited").clone(),
            stage,
            _scratch: scratch,
        }
    }

    fn played(scratch: Scratch) -> Self {
        let mut edited = Self::of(scratch);

        edited.stage.play(Game::default()).expect("it is played");
        edited.goes_on(3);

        edited
    }

    fn goes_on(&mut self, frames: usize) {
        for _ in 0..frames {
            self.stage.advance(A_SIXTIETH);
        }
    }

    fn becomes(&mut self, after: Scene, changed: impl FnOnce(Changed) -> Changed) {
        let entities: BTreeSet<Id> = self
            .scene
            .entities
            .keys()
            .chain(after.entities.keys())
            .filter(|id| self.scene.entities.get(id) != after.entities.get(id))
            .cloned()
            .collect();
        let whole = self.scene.whole != after.whole;

        self.scene = after;
        self.stage
            .change(
                &self.scene,
                &changed(Changed {
                    entities,
                    whole,
                    ..Changed::default()
                }),
            )
            .expect("it is changed");
    }

    fn edits(&mut self, with: impl FnOnce(&mut Scene)) -> Scene {
        let before = self.scene.clone();
        let mut after = before.clone();

        with(&mut after);
        self.becomes(after, |changed| changed);

        before
    }

    fn has<T: Part>(&self, of: &str) -> Option<&T> {
        let world = &self.stage.game.world;

        world.get(world.resource::<Known>().entity(&id(of))?)
    }

    fn y(&self, of: &str) -> f64 {
        place_of(&self.stage, of).expect("it is there").y
    }

    fn keeps_count(&self, of: &str, variable: &str) -> Option<laurus_scene::Value> {
        self.stage
            .held_in_the_game(&id(of))?
            .variables
            .get(variable)
            .cloned()
    }
}

fn puts<T: Part>(scene: &mut Scene, of: &str, with: impl FnOnce(&mut T)) {
    let written = scene.entities.get_mut(&id(of)).expect("it is written");
    let mut part = written.part::<T>().unwrap_or_default();

    with(&mut part);
    written.put(&part);
}

#[test]
fn what_is_changed_while_it_falls_or_is_led_goes_to_the_game_and_nothing_else_is_put_back() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));

    edited.goes_on(30);

    let (fell_to, rose_to) = (edited.y("crate"), edited.y("lift"));

    assert!(fell_to < 99.9 && rose_to > 0.1, "{fell_to} {rose_to}");

    let before = edited.edits(|scene| {
        puts::<Lamp>(scene, "lamp", |lamp| lamp.lumens = 900.0);
        puts::<laurus_physics::Solid>(scene, "crate", |solid| solid.friction = 0.9);
        scene.entities.get_mut(&id("lift")).expect("a lift").name = Some("A lift".to_owned());
    });

    assert_eq!(
        edited.has::<Lamp>("lamp").map(|lamp| lamp.lumens),
        Some(900.0)
    );
    assert_eq!((edited.y("crate"), edited.y("lift")), (fell_to, rose_to));

    edited.goes_on(1);

    let fell = fell_to - edited.y("crate");

    assert!(fell > 0.05, "it goes on falling as fast as it did: {fell}");

    edited.edits(|scene| {
        puts::<Place>(scene, "crate", |place| place.at = [7.0, 50.0, 0.0]);
        puts::<Place>(scene, "lift", |place| place.at = [-5.0, 20.0, 0.0]);
    });

    assert_eq!((edited.y("crate"), edited.y("lift")), (50.0, 20.0));

    edited.goes_on(2);

    let fell = 50.0 - edited.y("crate");

    assert!(
        (0.0..0.03).contains(&fell),
        "it falls from rest there: {fell}"
    );
    assert!(edited.y("lift") > 20.0);

    edited.becomes(before, |changed| changed);

    assert_eq!(
        edited.has::<Lamp>("lamp").map(|lamp| lamp.lumens),
        Some(100.0)
    );
    assert_eq!(edited.y("crate"), 100.0);

    edited.stage.stop();

    assert_eq!(edited.y("crate"), 100.0);
}

#[test]
fn what_is_held_by_hand_stays_there_until_it_is_let_go() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));
    let held = BTreeSet::from([id("crate")]);

    edited.stage.holds_by_hand(&held);

    let stands = edited.y("crate");

    edited.goes_on(20);

    assert_eq!(edited.y("crate"), stands);

    edited.edits(|scene| puts::<Place>(scene, "crate", |place| place.at[1] = 40.0));
    edited.stage.holds_by_hand(&held);
    edited.goes_on(20);

    assert_eq!(edited.y("crate"), 40.0);

    edited.stage.holds_by_hand(&BTreeSet::new());
    edited.goes_on(20);

    assert!(edited.y("crate") < 39.9);
}

#[test]
fn what_is_made_deleted_and_called_anew_comes_goes_and_keeps_its_own() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));

    let before = edited.edits(|scene| {
        let lift = scene.entities.get(&id("lift")).expect("a lift").clone();

        scene.entities.remove(&id("crate"));
        scene.entities.insert(id("second"), lift);
    });

    edited.goes_on(3);

    assert!(!is_there(&edited.stage, "crate"));
    assert!(edited.y("second") > 0.0);
    assert_eq!(
        edited.keeps_count("second", "came"),
        Some(laurus_scene::Value::Number(1.0))
    );

    edited.becomes(before, |changed| changed);

    assert!(!is_there(&edited.stage, "second"));
    assert_eq!(edited.y("crate"), 100.0);

    edited.goes_on(10);

    let rose_to = edited.y("lift");
    let mut after = edited.scene.clone();

    let lift = after.entities.remove(&id("lift")).expect("a lift");

    after.entities.insert(id("hoist"), lift);
    edited.becomes(after, |changed| Changed {
        called_anew: vec![[id("lift"), id("hoist")]],
        ..changed
    });

    assert!(!is_there(&edited.stage, "lift"));
    assert_eq!(edited.y("hoist"), rose_to);
}

#[test]
fn what_is_kept_from_the_game_changes_the_scene_alone() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));

    moves(&mut edited.stage, "lamp", [3.0, 9.0, 0.0]);

    let mut after = edited.scene.clone();

    puts::<Place>(&mut after, "lamp", |place| place.at = [3.0, 9.0, 0.0]);

    let before = edited.scene.clone();
    let kept = |changed: Changed| Changed {
        kept: changed.entities.clone(),
        ..changed
    };

    edited.becomes(after, kept);
    edited.becomes(before, kept);

    assert_eq!(edited.y("lamp"), 9.0);

    edited.stage.stop();

    assert_eq!(edited.y("lamp"), 2.0);
}

#[test]
fn the_whole_scene_a_part_and_what_hangs_from_what_are_led_and_a_ring_is_refused() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));

    {
        let world = &mut edited.stage.game.world;
        let known = world.resource::<Known>();
        let [lamp, lift] = ["lamp", "lift"].map(|of| known.entity(&id(of)).expect("it is there"));

        world.entity_mut(lift).insert(ChildOf(lamp));

        let mut skies = world.query::<(&Whole, &mut laurus_scene::Sky)>();

        skies.single_mut(world).expect("a sky").1.haze = 7.0;
    }

    edited.edits(|scene| {
        puts::<Lamp>(scene, "crate", |lamp| lamp.lumens = 5.0);

        let sky = scene.whole.get_mut("sky").expect("a sky");

        sky.insert("lux".to_owned(), 900.0.into());

        let lamp = scene.entities.get_mut(&id("lamp")).expect("a lamp");

        lamp.parent = Some(id("lift"));
    });

    let world = &mut edited.stage.game.world;
    let mut skies = world.query::<(&Whole, &laurus_scene::Sky)>();

    let sky = skies.single(world).expect("a sky").1.clone();

    assert_eq!((sky.lux, sky.haze), (900.0, 7.0));
    assert!(edited.has::<Lamp>("crate").is_some());
    assert_eq!(
        edited.stage.take_what_was_not_led(),
        [Unled::WouldHangFromItself { id: id("lamp") }]
    );
    assert!(edited.stage.take_what_was_not_led().is_empty());
}

#[test]
fn a_paused_game_takes_a_change_at_once_and_one_held_at_a_mark_as_it_goes_on() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));

    edited.stage.game.world.resource_mut::<Clock>().is_paused = true;
    edited.goes_on(2);
    edited.edits(|scene| puts::<Place>(scene, "crate", |place| place.at[1] = 40.0));
    edited.goes_on(2);

    assert_eq!(edited.y("crate"), 40.0);

    edited.stage.game.world.resource_mut::<Clock>().is_paused = false;
    edited.stage.halts_at(vec![Halt {
        file: "lift.rhai".to_owned(),
        line: 8,
        only_if: None,
    }]);

    let began = Instant::now();

    while edited.stage.stands_still().is_none() && began.elapsed() < Duration::from_secs(10) {
        edited.stage.advance(A_SIXTIETH);
        sleep(Duration::from_millis(1));
    }

    assert!(edited.stage.stands_still().is_some());

    edited.edits(|scene| puts::<Lamp>(scene, "lamp", |lamp| lamp.lumens = 700.0));

    assert!(edited.stage.owes_the_game_a_change());

    edited.stage.halts_at(Vec::new());
    edited.stage.goes_on(Onward::RunsOn);
    edited.goes_on(3);

    assert!(!edited.stage.owes_the_game_a_change());
    assert_eq!(
        edited.has::<Lamp>("lamp").map(|lamp| lamp.lumens),
        Some(700.0)
    );
}

#[test]
fn a_game_started_over_begins_as_the_scene_is_written_now() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(YARD));

    edited.edits(|scene| {
        puts::<Lamp>(scene, "lamp", |lamp| lamp.lumens = 700.0);
        scene
            .entities
            .insert(id("post"), Written::default().with(&Place::default()));
    });
    edited
        .stage
        .start_over(Game::default())
        .expect("it starts over");

    assert_eq!(
        edited.has::<Lamp>("lamp").map(|lamp| lamp.lumens),
        Some(700.0)
    );
    assert!(is_there(&edited.stage, "post"));
}

#[test]
fn what_stands_in_a_region_takes_a_change_whether_it_is_here_or_not() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(land());

    assert!(until(&mut edited.stage, |stage| is_there(
        stage,
        "village/yard/hen"
    )));

    moves(&mut edited.stage, "village/pot", [2.0, 5.0, 0.0]);
    moves(&mut edited.stage, "village/crate", [1.0, 5.0, 0.0]);
    edited.edits(|scene| {
        puts::<Place>(scene, "village/pot", |place| place.bearing = 45.0);
        puts::<Place>(scene, "village/yard/hen", |place| place.at[1] = 6.0);
    });

    let turned = |edited: &Edited| {
        let place = edited.has::<Place>("village/pot").expect("a pot");

        (place.at[1], place.bearing)
    };

    assert_eq!(turned(&edited), (5.0, 45.0));

    edited.stage.looks_from(FAR);

    assert!(until(&mut edited.stage, |stage| !is_there(
        stage,
        "village/pot"
    )));

    edited.edits(|scene| {
        puts::<Place>(scene, "village/pot", |place| place.bearing = 90.0);
        puts::<Place>(scene, "village/crate", |place| place.at[1] = 8.0);
        puts::<Place>(scene, "village/yard/hen", |place| place.at[1] = 7.0);
        scene.entities.remove(&id("village/sail"));
    });
    edited.goes_on(3);

    assert!(!is_there(&edited.stage, "village/pot"));

    edited.stage.looks_from(NEAR);

    assert!(until(&mut edited.stage, |stage| is_there(
        stage,
        "village/yard/hen"
    )));
    assert_eq!(turned(&edited), (5.0, 90.0));
    assert_eq!(edited.y("village/crate"), 8.0);
    assert_eq!(edited.y("village/yard/hen"), 7.0);
    assert!(!is_there(&edited.stage, "village/sail"));
}

#[test]
fn a_region_comes_to_be_and_ceases_to_be_one_while_it_is_played() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(land());

    assert!(until(&mut edited.stage, |stage| is_there(
        stage,
        "village/pot"
    )));

    let is_no_region = |scene: &mut Scene| {
        let village = scene.entities.get_mut(&id("village")).expect("a village");

        village.parts.remove(Region::NAME);
    };

    edited.edits(is_no_region);
    edited.stage.looks_from(FAR);
    edited.goes_on(30);

    assert!(is_there(&edited.stage, "village/pot"));

    edited.edits(|scene| puts::<Region>(scene, "village", |region| region.reach = 50.0));

    assert!(until(&mut edited.stage, |stage| !is_there(
        stage,
        "village/pot"
    )));

    edited.edits(is_no_region);
    edited.goes_on(3);

    assert!(is_there(&edited.stage, "village/pot"));

    let taken = edited.edits(|scene| {
        scene
            .entities
            .retain(|other, _| *other != id("village") && !other.is_in(&id("village")));
    });

    edited.goes_on(3);

    assert!(!is_there(&edited.stage, "village") && !is_there(&edited.stage, "village/pot"));

    let mut after = taken;

    puts::<Region>(&mut after, "village", |region| region.reach = 50.0);
    edited.becomes(after, |changed| changed);
    edited.goes_on(30);

    assert!(is_there(&edited.stage, "village") && !is_there(&edited.stage, "village/pot"));

    edited.stage.looks_from(NEAR);

    assert!(until(&mut edited.stage, |stage| is_there(
        stage,
        "village/pot"
    )));
}

#[test]
fn a_cutscene_goes_on_leading_what_it_leads_as_the_rest_is_changed() {
    if gpu_is_skipped() {
        return;
    }

    let mut edited = Edited::played(yard(&format!(
        "{YARD}
[entities.dusk]
cutscene = {{ plays = true, lasts = 10.0 }}

[entities.dims]
parent = \"dusk\"
lane = {{ of = \"lamp\", sets = \"lamp.lumens\", keys = \"0 800\\n8 100\" }}
"
    )));
    let lit = |edited: &Edited| {
        let lamp = edited.has::<Lamp>("lamp").expect("a lamp");

        (lamp.lumens, lamp.kelvin)
    };

    edited.goes_on(30);

    let (dimmed, _) = lit(&edited);

    edited.edits(|scene| puts::<Lamp>(scene, "lamp", |lamp| lamp.kelvin = 2000.0));

    assert_eq!(lit(&edited), (dimmed, 2000.0));

    edited.goes_on(30);

    let (dimmer, kelvin) = lit(&edited);

    assert!((100.0..dimmed).contains(&dimmer), "{dimmer} after {dimmed}");
    assert!(dimmed < 800.0);
    assert_eq!(kelvin, 2000.0);
}
