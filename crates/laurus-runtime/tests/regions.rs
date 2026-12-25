use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

use bevy_ecs::change_detection::Tick;
use glam::DVec3;
use laurus_asset::Plain;
use laurus_physics::{Embodied, Physics};
use laurus_runtime::{
    Beside, Effort, EyeId, Game, PrefabFiles, Size, Stage, Validation, without_a_window,
};
use laurus_scene::{Clock, Id, Known, Place};

use crate::{gpu_is_skipped, staging::Scratch};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const COMES_WITHIN: Duration = Duration::from_secs(30);

const LAND: &str = r#"
laurus = "scene"
version = 1

[entities.eyes]
place.at = [0.0, 2.0, 0.0]
view = {}

[entities.village]
from = "village.toml"
place.at = [10.0, 0.0, 0.0]
region.reach = 50.0
script.file = "scripts/village.rhai"
"#;

const VILLAGE: &str = r#"
laurus = "scene"
version = 1

[entities.crate]
place.at = [1.0, 0.0, 0.0]

[entities.pot]
place.at = [2.0, 0.0, 0.0]

[entities.mill]
place.at = [0.0, 0.0, 0.0]
script.file = "scripts/mill.rhai"

[entities.sail]
parent = "mill"
place.at = [0.0, 3.0, 0.0]

[entities.yard]
from = "yard.toml"
place.at = [5.0, 0.0, 0.0]
region.reach = 30.0
"#;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.hen]
place.at = [0.5, 0.0, 0.0]
"#;

const A_STACK_FAR_OFF: &str = r#"
laurus = "scene"
version = 1

[entities.eyes]
place.at = [0.0, 2.0, 0.0]
view = {}

[entities.village]
from = "village.toml"
place = { at = [10.0, 0.3, 0.1], bearing = 33.0 }
region.reach = 50.0
"#;

const A_STACK: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [20.0, 1.0, 20.0]

[entities.low]
place = { at = [1.0, 0.6, 0.0], bearing = 10.0 }
solid = {}
body = {}

[entities.high]
place = { at = [1.2, 1.7, 0.1], bearing = 50.0 }
solid = {}
body = {}
"#;

const COUNTS_HOW_OFTEN_IT_CAME: &str = r#"
let came = 0;

fn told(what, with_it) {
    if what == "came" { came += 1; }

    me.place.at.y = -came;
}
"#;

const TURNS: &str = r#"
let turned = 0;

fn begins() {
    if find("village/crate") == () { turned = -1000; }
}

fn each_frame(seconds) {
    if seconds == 0.0 { return; }

    turned += 1;
    me.place.at.y = turned;
}
"#;

pub fn land() -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");

    for (file, text) in [
        ("scene.toml", LAND),
        ("village.toml", VILLAGE),
        ("yard.toml", YARD),
        ("scripts/village.rhai", COUNTS_HOW_OFTEN_IT_CAME),
        ("scripts/mill.rhai", TURNS),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    scratch
}

pub fn place_of(stage: &Stage, id: &str) -> Option<DVec3> {
    let world = &stage.game.world;
    let entity = world.resource::<Known>().entity(&Id::new(id)?)?;

    Some(world.get::<Place>(entity)?.at.into())
}

pub fn is_there(stage: &Stage, id: &str) -> bool {
    place_of(stage, id).is_some()
}

pub fn until(stage: &mut Stage, holds: impl Fn(&Stage) -> bool) -> bool {
    let began = Instant::now();

    while !holds(stage) && began.elapsed() < COMES_WITHIN {
        sleep(Duration::from_millis(2));
        stage.advance(A_SIXTIETH);
    }

    holds(stage)
}

fn files_last_forgotten(stage: &Stage) -> Option<Tick> {
    stage
        .game
        .world
        .get_resource_change_ticks::<PrefabFiles>()
        .map(|ticks| ticks.changed)
}

pub fn moves(stage: &mut Stage, id: &str, at: [f64; 3]) {
    let world = &mut stage.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is there");

    world.get_mut::<Place>(entity).expect("a place").at = at;
}

pub const FAR: DVec3 = DVec3::new(900.0, 2.0, 0.0);
pub const NEAR: DVec3 = DVec3::new(0.0, 2.0, 0.0);

#[test]
fn a_region_comes_as_one_nears_it_and_is_found_as_it_was_left() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = land();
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
    let [here, away] = ["here", "away"].map(|slot| Id::new(slot).expect("an id"));

    let mut stage = open();

    assert!(is_there(&stage, "village/sail"));
    assert!(is_there(&stage, "village/yard/hen"));

    for _ in 0..10 {
        stage.advance(A_SIXTIETH);
    }

    let turned = place_of(&stage, "village/mill").expect("a mill").y;

    assert!(turned > 5.0, "{turned}");
    assert_eq!(place_of(&stage, "village").map(|at| at.y), Some(-1.0));

    moves(&mut stage, "village/crate", [1.0, 0.0, 7.0]);
    moves(&mut stage, "village/yard/hen", [0.5, 4.0, 0.0]);

    let pot = stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("village/pot").expect("an id"))
        .expect("a pot");

    stage.game.world.despawn(pot);
    stage.save(&here, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");
    stage.looks_from(FAR);

    assert!(until(&mut stage, |stage| !is_there(stage, "village/mill")));
    assert!(until(&mut stage, |stage| !is_there(stage, "village/yard")));
    assert!(is_there(&stage, "village"));

    stage.save(&away, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let is_as_it_was_left = |stage: &Stage| {
        assert_eq!(
            place_of(stage, "village/crate"),
            Some(DVec3::new(1.0, 0.0, 7.0))
        );
        assert_eq!(
            place_of(stage, "village/yard/hen"),
            Some(DVec3::new(0.5, 4.0, 0.0))
        );
        assert!(!is_there(stage, "village/pot"));
    };
    let mill_turns = |stage: &Stage| {
        place_of(stage, "village/mill").is_some_and(|mill| mill.y > turned + 3.0)
            && is_there(stage, "village/yard/hen")
    };

    stage.looks_from(NEAR);

    assert!(until(&mut stage, mill_turns));

    is_as_it_was_left(&stage);

    assert_eq!(place_of(&stage, "village").map(|at| at.y), Some(-2.0));

    let mut again = open();

    again.load(&away, Game::default()).expect("it comes back");

    assert!(!is_there(&again, "village/mill"));

    again.looks_from(NEAR);

    assert!(until(&mut again, mill_turns));

    is_as_it_was_left(&again);

    again.load(&here, Game::default()).expect("it comes back");

    is_as_it_was_left(&again);

    assert!(until(&mut again, mill_turns));
}

fn is_asleep(stage: &Stage, id: &str) -> bool {
    let world = &stage.game.world;

    world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .and_then(|entity| world.get::<Embodied>(entity))
        .is_some_and(|embodied| world.resource::<Physics>().is_asleep(embodied))
}

#[test]
fn what_slept_in_a_region_sleeps_on_where_it_lay_once_the_region_is_back() {
    const STACKED: [&str; 2] = ["village/low", "village/high"];

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), A_STACK_FAR_OFF).expect("a file");
    fs::write(scratch.path("village.toml"), A_STACK).expect("a file");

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

    let all_sleep = |stage: &Stage| STACKED.iter().all(|id| is_asleep(stage, id));
    let lie = |stage: &Stage| STACKED.map(|id| place_of(stage, id));

    assert!(until(&mut stage, all_sleep));

    let lay = lie(&stage);

    stage.looks_from(FAR);

    assert!(until(&mut stage, |stage| !is_there(stage, "village/low")));

    stage.looks_from(NEAR);

    assert!(until(&mut stage, |stage| is_there(stage, "village/high")));

    let mut woken = 0;

    for _ in 0..60 {
        let is_a_body = |stage: &Stage| {
            let mut bodies = stage.game.world.try_query::<&Embodied>().expect("bodies");

            bodies.iter(&stage.game.world).count() == STACKED.len()
        };

        stage.advance(A_SIXTIETH);
        woken += usize::from(is_a_body(&stage) && !all_sleep(&stage));
    }

    assert_eq!(woken, 0);
    assert!(all_sleep(&stage));
    assert_eq!(lay, lie(&stage));
}

#[test]
fn a_region_is_here_while_any_eye_is_near_it_and_goes_once_none_is() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = land();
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

    let mut view = stage.view(None).expect("a view");

    view.position = NEAR;

    let near = Beside {
        eye: EyeId(1),
        view,
        size: Size {
            width: 64,
            height: 64,
        },
        effort: Effort::LIVE,
        reveals: None,
        one_frame_in: 1,
        rests_after: None,
    };

    stage.also_shows([near]);
    stage.looks_from(FAR);

    for _ in 0..30 {
        stage.advance(A_SIXTIETH);
    }

    assert!(is_there(&stage, "village/mill"));

    stage.also_shows([]);

    assert!(until(&mut stage, |stage| !is_there(stage, "village/mill")));

    stage.also_shows([near]);

    assert!(until(&mut stage, |stage| is_there(stage, "village/mill")));
}

#[test]
fn a_region_written_again_is_followed_where_it_is_here_and_where_it_is_away() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = land();
    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let crate_stands = |across: f64| {
        move |stage: &Stage| place_of(stage, "village/crate") == Some(DVec3::new(across, 0.0, 0.0))
    };
    let writes = |across: f64| {
        let text = VILLAGE.replace("[1.0, 0.0, 0.0]", &format!("[{across:?}, 0.0, 0.0]"));

        fs::write(scratch.path("village.toml"), text).expect("a file");
    };

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    moves(&mut stage, "village/pot", [0.0, 9.0, 0.0]);
    writes(3.0);

    assert!(until(&mut stage, crate_stands(3.0)));
    assert_eq!(
        place_of(&stage, "village/pot"),
        Some(DVec3::new(0.0, 9.0, 0.0))
    );

    stage.looks_from(FAR);

    assert!(until(&mut stage, |stage| !is_there(stage, "village/mill")));

    let forgotten_before = files_last_forgotten(&stage);

    writes(6.0);

    assert!(until(&mut stage, |stage| {
        files_last_forgotten(stage) != forgotten_before
    }));
    assert!(!is_there(&stage, "village/mill"));

    stage.looks_from(NEAR);

    assert!(until(&mut stage, |stage| is_there(stage, "village/mill")));
    assert!(crate_stands(6.0)(&stage));
    assert_eq!(
        place_of(&stage, "village/pot"),
        Some(DVec3::new(0.0, 9.0, 0.0))
    );
}

const ISLES: &str = r#"
laurus = "scene"
version = 1

[entities.eyes]
place.at = [0.0, 2.0, 0.0]
view = {}

[entities.isle]
from = "isle.toml"
region.reach = 400.0

[entities.islet]
from = "islet.toml"
place.at = [200.0, 0.0, 0.0]
region.reach = 400.0
"#;

fn isles_that_may_take(megabytes: u32) -> Scratch {
    let scratch = Scratch::with_a_scene();

    for isle in ["isle", "islet"] {
        let mut text = "laurus = \"scene\"\nversion = 1\n".to_owned();

        for (which, plain) in [Plain::Figure, Plain::Rover, Plain::Face, Plain::Ball]
            .into_iter()
            .enumerate()
        {
            let file = format!("models/{isle}-{which}.glb");

            fs::write(scratch.path(&file), plain.as_glb()).expect("a model");
            text.push_str(&format!(
                "[entities.thing-{which}]\nplace.at = [{which}.0, 0.0, 0.0]\nmodel.file = \"{file}\"\n"
            ));
        }

        fs::write(scratch.path(&format!("{isle}.toml")), text).expect("a file");
    }

    fs::write(scratch.path("scene.toml"), ISLES).expect("a file");
    fs::write(
        scratch.path("project.toml"),
        format!("laurus = \"project\"\nversion = 2\nmemory_for_regions = {megabytes}\n"),
    )
    .expect("a project");

    scratch
}

#[test]
fn the_farthest_region_goes_where_there_is_no_room_and_never_one_that_is_stood_in() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();
    let are_here = |stage: &Stage| ["isle/thing-0", "islet/thing-0"].map(|id| is_there(stage, id));

    let [roomy, narrow] = [1000, 1].map(|megabytes| {
        let scratch = isles_that_may_take(megabytes);
        let stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        (scratch, stage)
    });
    let (_kept, mut roomy) = roomy;
    let (_also_kept, mut narrow) = narrow;

    for stage in [&mut roomy, &mut narrow] {
        stage.wait_for_what_is_coming();

        for _ in 0..120 {
            stage.advance(A_SIXTIETH);
            sleep(Duration::from_millis(1));
        }
    }

    assert_eq!(are_here(&roomy), [true, true]);
    assert_eq!(are_here(&narrow), [true, false]);

    narrow.looks_from(DVec3::new(200.0, 2.0, 0.0));
    moves(&mut narrow, "eyes", [200.0, 2.0, 0.0]);

    assert!(until(&mut narrow, |stage| are_here(stage) == [false, true]));

    for _ in 0..120 {
        narrow.advance(A_SIXTIETH);

        assert_eq!(are_here(&narrow), [false, true]);
    }
}

const SUMMONS: &str = r#"
fn begins() { find("village").bring_in_region(); }
"#;

#[test]
fn a_scene_clock_waits_at_its_beginning_for_a_region_a_script_asks_for_as_it_begins() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = land();
    let waits_for_a_script = LAND.replace(
        "region.reach = 50.0",
        "region.reach = 50.0\nregion.comes = \"asked\"",
    );

    fs::write(scratch.path("scene.toml"), waits_for_a_script).expect("a file");
    fs::write(scratch.path("scripts/village.rhai"), SUMMONS).expect("a file");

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

    assert!(!is_there(&stage, "village/mill"));
    assert!(until(&mut stage, |stage| is_there(stage, "village/mill")));
    assert!(stage.game.world.resource::<Clock>().since_the_start <= A_SIXTIETH);
}
