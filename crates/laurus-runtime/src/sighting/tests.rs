use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_interface::Words;
use laurus_platform::{Event, Position};
use laurus_scene::{Id, Known, View};
use laurus_script::Faults;

use super::{
    LookedThrough, eyes_of, looks_from_now_on, on_the_screen_now, pointer_at, screen_in_lengths,
    shown_at, under_screen,
};
use crate::{
    cuts::{Cuts, Looking},
    cutscenes::{Cutscene, filmed},
    game::{Game, STEP, Seat, Taped},
    interface::Pointing,
    saves::Saved,
    scenario::Scenario,
    stage::{Folders, looking_at, watched},
};

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

const ASKER: &str = r#"
fn begins() { each_frame(0.0); }

fn each_frame(seconds) {
    let notes = find("notes");
    let at = pointer_at();

    if at == () {
        notes.words.says = "no pointer";
        return;
    }

    let it = under_screen(at.x, at.y);
    let met = ray(it.from, it.toward, 100.0);

    notes.words.says = if met == () { "nothing" } else { met.entity.id };
}
"#;

const IN_DEPTH: &str = r#"laurus = "scene"
version = 1

[entities.carries]
place = { at = [2, 1, 4], bearing = 25 }

[entities.eyes]
parent = "carries"
place = { at = [0.5, 0.5, 2], pitch = -8, roll = 12 }
view = { field = 55 }

[entities.other]
place = { at = [-12, 2, 0], bearing = 90 }
view = { field = 30 }

[entities.box]
place = { at = [-1, 1, -8] }
solid = {}

[entities.asker]
script = { file = "asker.rhai" }

[entities.notes]
words = {}
"#;

const FLAT: &str = r#"laurus = "scene"
version = 1

[flat]
high = 10

[entities.eyes]
place = { at = [3, 2, 0] }
view = {}

[entities.box]
place = { at = [6, 4, 0] }
solid = {}

[entities.asker]
script = { file = "asker.rhai" }

[entities.notes]
words = {}
"#;

const SHOT: &str = r#"
[entities.arrival]
cutscene = { lasts = 1 }

[entities.shot]
parent = "arrival"
place = { at = [0, 9, 9] }
view = { field = 40 }
shot = {}
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn with(scene: &str) -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-sighting-{}-{}",
            process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");
        fs::write(folder.join("asker.rhai"), ASKER).expect("a script");
        fs::write(folder.join("a.toml"), scene).expect("a scene");

        Self(folder)
    }

    fn opened(&self, saved: Option<Saved>) -> Scenario {
        let folders = Folders {
            sources: self.0.clone(),
            library: self.0.join("library"),
            settings: self.0.join("settings"),
            saves: self.0.join("saves"),
            upscalers: self.0.join("upscalers"),
            packs: self.0.join("packs"),
        };

        let mut scenario =
            Scenario::open_undrawn(&self.0.join("a.toml"), &folders, saved, Game::default())
                .expect("a scenario");

        let eyes = scenario
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new("eyes").expect("an id"))
            .filter(|eyes| scenario.game.world.get::<View>(*eyes).is_some());

        if let Some(eyes) = eyes {
            scenario.game.world.resource_mut::<Seat>().watches = Some(eyes);
        }

        scenario.advance(STEP, &[]);

        scenario
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn entity(scenario: &Scenario, name: &str) -> Entity {
    scenario
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn notes(scenario: &Scenario) -> String {
    let faults = &scenario.game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    scenario
        .game
        .world
        .get::<Words>(entity(scenario, "notes"))
        .expect("words")
        .says
        .clone()
}

fn position(scenario: &Scenario) -> DVec3 {
    watched(&scenario.game.world).expect("watched").position
}

fn pointed_at(scenario: &mut Scenario, place: DVec3) {
    let [_, high] = scenario.game.world.resource::<Pointing>().screen;
    let shown = shown_at(&scenario.game.world, place).expect("watched");

    let pixels_a_length = f64::from(high) / 1080.0;
    let to = Position {
        x: f64::from(shown.at[0]) * pixels_a_length,
        y: f64::from(shown.at[1]) * pixels_a_length,
    };

    scenario.advance(STEP, &[Event::PointerMoved { to }]);
}

fn assert_points_come_back(scenario: &Scenario) {
    let world = &scenario.game.world;
    let [wide, high] = screen_in_lengths(world);

    for at in [
        [wide / 2.0, high / 2.0],
        [0.0, 0.0],
        [wide, 0.0],
        [0.0, high],
        [wide, high],
    ] {
        let (from, toward) = under_screen(world, at).expect("watched");

        for metres in [3.0, 40.0] {
            let shown = shown_at(world, from + toward.as_dvec3() * metres).expect("watched");
            let strays = [0, 1].map(|axis| (f64::from(shown.at[axis]) - at[axis]).abs());

            assert!(strays.iter().all(|stray| *stray < 0.1), "{at:?} {shown:?}");
            assert!(shown.metres_ahead > 0.0, "{shown:?}");
        }
    }
}

#[test]
fn a_place_along_the_ray_under_a_point_is_shown_at_that_point() {
    for scene in [IN_DEPTH, FLAT] {
        let scratch = Scratch::with(scene);
        let mut scenario = scratch.opened(None);

        for screen in [[1920, 1080], [3440, 1440], [800, 1280]] {
            scenario.game.world.resource_mut::<Pointing>().screen = screen;

            assert_points_come_back(&scenario);
        }
    }
}

#[test]
fn a_view_that_is_turned_and_carried_is_looked_out_of_as_it_stands() {
    let scratch = Scratch::with(IN_DEPTH);
    let scenario = scratch.opened(None);
    let world = &scenario.game.world;
    let view = on_the_screen_now(world).expect("watched");

    let (from, toward) = under_screen(world, [960.0, 540.0]).expect("watched");

    assert_eq!(from, view.position);
    assert!(toward.distance(view.toward.normalize_or(Vec3::NEG_Z)) < 1e-5);
    assert!(view.position.distance(DVec3::new(2.0, 1.0, 4.0)) > 1.0);
}

#[test]
fn a_place_in_the_eye_or_behind_it_is_shown_in_numbers_that_are_finite() {
    let scratch = Scratch::with(IN_DEPTH);
    let scenario = scratch.opened(None);
    let world = &scenario.game.world;

    let view = on_the_screen_now(world).expect("watched");
    let behind = view.position - view.toward.as_dvec3() * 5.0;

    for place in [
        view.position,
        behind,
        DVec3::splat(1e300),
        DVec3::splat(-1e300),
    ] {
        let shown = shown_at(world, place).expect("watched");

        assert!(shown.at.iter().all(|side| side.is_finite()), "{shown:?}");
        assert!(shown.metres_ahead.is_finite(), "{shown:?}");
    }

    let shown = shown_at(world, behind).expect("watched");
    let (_, toward) = under_screen(world, [1e300, -1e300]).expect("watched");

    assert!(shown.metres_ahead < -4.9, "{shown:?}");
    assert!(toward.is_finite(), "{toward}");
}

#[test]
fn a_ray_under_the_pointer_finds_the_box_that_is_seen_there() {
    for (scene, at) in [
        (IN_DEPTH, DVec3::new(-1.0, 1.0, -8.0)),
        (FLAT, DVec3::new(6.0, 4.0, 0.0)),
    ] {
        let scratch = Scratch::with(scene);
        let mut scenario = scratch.opened(None);

        pointed_at(&mut scenario, at);

        assert_eq!(notes(&scenario), "box");

        pointed_at(&mut scenario, at + DVec3::new(0.0, 2.0, 0.0));

        assert_eq!(notes(&scenario), "nothing");
    }
}

#[test]
fn there_is_no_pointer_off_the_screen_while_it_is_held_or_by_a_pad() {
    let scratch = Scratch::with(IN_DEPTH);
    let mut scenario = scratch.opened(None);
    let moved = |x, y| Event::PointerMoved {
        to: Position { x, y },
    };

    assert_eq!(pointer_at(&scenario.game.world), None);
    assert_eq!(notes(&scenario), "no pointer");

    scenario.advance(STEP, &[moved(960.0, 540.0)]);

    assert_eq!(pointer_at(&scenario.game.world), Some([960.0, 540.0]));

    for gone in [
        Event::PointerLeft,
        Event::PointerHeld(true),
        moved(-4.0, 10.0),
    ] {
        scenario.advance(STEP, &[moved(10.0, 10.0), gone]);

        assert_eq!(pointer_at(&scenario.game.world), None);
    }

    scenario.advance(STEP, &[moved(10.0, 10.0)]);
    scenario.game.world.resource_mut::<Pointing>().is_by_a_pad = true;

    assert_eq!(pointer_at(&scenario.game.world), None);
}

#[test]
fn nothing_is_said_of_a_screen_where_nothing_is_watched() {
    let scratch = Scratch::with(&IN_DEPTH.replace("view = { field = 55 }\n", ""));
    let scenario = scratch.opened(None);
    let world = &scenario.game.world;

    assert_eq!(under_screen(world, [1.0, 1.0]), None);
    assert_eq!(shown_at(world, DVec3::ZERO), None);
    assert_eq!(eyes_of(world), None);
}

#[test]
fn a_tape_played_again_answers_as_the_game_did() {
    let scratch = Scratch::with(IN_DEPTH);
    let at = DVec3::new(-1.0, 1.0, -8.0);
    let mut first = scratch.opened(None);
    let mut again = scratch.opened(None);
    let mut heard = Vec::new();

    first.game.record();
    pointed_at(&mut first, at);
    heard.push(notes(&first));
    first.advance(STEP, &[Event::PointerLeft]);
    heard.push(notes(&first));
    pointed_at(&mut first, at);
    heard.push(notes(&first));

    let tape: Vec<Taped> = first.game.recorded();
    let replayed: Vec<String> = tape
        .iter()
        .map(|frame| {
            again.replay(std::slice::from_ref(frame));
            notes(&again)
        })
        .collect();

    assert_eq!(heard, ["box", "no pointer", "box"]);
    assert_eq!(replayed, heard);
}

fn looks(scenario: &Scenario) -> Looking {
    let world = &scenario.game.world;
    let eye = watched(world).expect("watched");

    let filmed = filmed(world, Some(eye));

    looking_at(
        world,
        filmed.map(|filmed| filmed.take),
        filmed.map_or(eye, |filmed| filmed.view).position,
    )
}

fn cuts_in(scenario: &mut Scenario, cuts: &mut Cuts, frames: u32) -> usize {
    (0..frames)
        .filter(|_| {
            scenario.advance(STEP, &[]);
            cuts.is_one_to(looks(scenario), STEP)
        })
        .count()
}

fn looks_through(scenario: &mut Scenario, name: Option<&str>, seconds: f64) {
    let eyes = name.map(|name| entity(scenario, name));

    looks_from_now_on(&mut scenario.game.world, eyes, seconds);
}

#[test]
fn another_view_is_seen_through_at_once_in_a_cut_or_gone_over_to_without_one() {
    let near = IN_DEPTH.replace("at = [-12, 2, 0], bearing = 90", "at = [4, 2, 6]");
    let scratch = Scratch::with(&near);
    let mut scenario = scratch.opened(None);
    let mut cuts = Cuts::default();

    let own = position(&scenario);
    let other = DVec3::new(4.0, 2.0, 6.0);

    assert_eq!(cuts_in(&mut scenario, &mut cuts, 2), 0);

    looks_through(&mut scenario, Some("other"), 0.0);

    assert_eq!(cuts_in(&mut scenario, &mut cuts, 3), 1);
    assert_eq!(position(&scenario), other);
    assert_eq!(
        eyes_of(&scenario.game.world),
        Some(entity(&scenario, "other"))
    );

    looks_through(&mut scenario, None, 0.5);

    assert_eq!(
        eyes_of(&scenario.game.world),
        Some(entity(&scenario, "eyes"))
    );
    assert_eq!(cuts_in(&mut scenario, &mut cuts, 15), 0);

    let midway = position(&scenario);

    assert!(midway.distance(other) > 0.1, "{midway}");
    assert!(midway.distance(own) > 0.1, "{midway}");
    assert_eq!(cuts_in(&mut scenario, &mut cuts, 20), 0);
    assert!(position(&scenario).distance(own) < 1e-9);

    looks_through(&mut scenario, Some("other"), 0.5);

    assert_eq!(cuts_in(&mut scenario, &mut cuts, 5), 0);

    looks_through(&mut scenario, Some("other"), 0.0);

    assert_eq!(cuts_in(&mut scenario, &mut cuts, 3), 1);
    assert_eq!(position(&scenario), other);
}

#[test]
fn a_shot_has_the_last_word_and_gives_back_the_view_looked_through() {
    let scratch = Scratch::with(&format!("{IN_DEPTH}{SHOT}"));
    let mut scenario = scratch.opened(None);
    let mut cuts = Cuts::default();
    let arrival = entity(&scenario, "arrival");
    let seen = |scenario: &Scenario| {
        on_the_screen_now(&scenario.game.world)
            .expect("watched")
            .position
    };

    looks_through(&mut scenario, Some("other"), 0.0);
    cuts_in(&mut scenario, &mut cuts, 2);
    scenario
        .game
        .world
        .get_mut::<Cutscene>(arrival)
        .expect("a cutscene")
        .plays = true;

    assert_eq!(cuts_in(&mut scenario, &mut cuts, 10), 1);
    assert_eq!(seen(&scenario), DVec3::new(0.0, 9.0, 9.0));
    assert_eq!(cuts_in(&mut scenario, &mut cuts, 80), 1);
    assert_eq!(seen(&scenario), DVec3::new(-12.0, 2.0, 0.0));
    assert_eq!(
        eyes_of(&scenario.game.world),
        Some(entity(&scenario, "other"))
    );
}

#[test]
fn a_view_that_is_removed_gives_back() {
    let scratch = Scratch::with(IN_DEPTH);
    let mut scenario = scratch.opened(None);
    let mut cuts = Cuts::default();
    let own = position(&scenario);
    let other = entity(&scenario, "other");

    looks_through(&mut scenario, Some("other"), 2.0);
    cuts_in(&mut scenario, &mut cuts, 10);
    scenario.game.world.despawn(other);

    assert_eq!(cuts_in(&mut scenario, &mut cuts, 3), 1);
    assert!(position(&scenario).distance(own) < 1e-9);
    assert_eq!(
        eyes_of(&scenario.game.world),
        Some(entity(&scenario, "eyes"))
    );
}

#[test]
fn what_is_looked_through_is_kept_in_a_save_and_a_save_without_it_loads() {
    let scratch = Scratch::with(IN_DEPTH);
    let mut first = scratch.opened(None);
    let path = scratch.0.join("kept.toml");
    let saved = |scenario: &mut Scenario| {
        scenario
            .taken("a.toml", &Default::default())
            .written_to(&path)
            .expect("a save");

        fs::read_to_string(&path).expect("it")
    };
    let loaded = |text: &str| {
        let game = Game::default();
        let saved = Saved::understood(text, game.registry()).expect("a save");

        scratch.opened(Some(saved))
    };

    let plain = saved(&mut first);

    looks_through(&mut first, Some("other"), 0.0);
    first.advance(STEP, &[]);

    let kept = saved(&mut first);
    let back = loaded(&kept);
    let without = loaded(&plain);

    assert!(!plain.contains("looks_through"), "{plain}");
    assert!(kept.contains("looks_through = \"other\""), "{kept}");
    assert_eq!(position(&back), DVec3::new(-12.0, 2.0, 0.0));
    assert_eq!(without.game.world.resource::<LookedThrough>().eyes, None);
}

#[test]
fn a_script_chooses_the_view_and_is_refused_what_has_none() {
    let script = r#"
fn each_frame(seconds) {
    if looks_through() == () {
        return;
    }

    let said = "";

    try { look_through(find("box")) } catch { said += "no view, " }

    look_through(find("other"));
    said += looks_through().id;
    look_through(());
    said += " " + looks_through().id + " " + screen_size().wide;

    let notes = find("notes");
    notes.words.says = said;
}
"#;
    let scratch = Scratch::with(IN_DEPTH);

    fs::write(scratch.0.join("asker.rhai"), script).expect("a script");

    let scenario = scratch.opened(None);

    assert_eq!(notes(&scenario), "no view, other eyes 1920.0");
}
