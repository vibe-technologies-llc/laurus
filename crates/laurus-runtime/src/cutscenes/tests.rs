use std::{f32::consts::FRAC_PI_2, path::Path, sync::Arc, time::Duration};

use bevy_ecs::{component::Component, entity::Entity, world::Mut};
use glam::{Affine3A, DVec3, Quat, Vec3};
use laurus_asset::{Between as Goes, Clip, Joint, Keys, Rig, Skin, Track, rows_of};
use laurus_audio::Piece;
use laurus_interface::{Speech, Tongue, Vocabulary, Words};
use laurus_platform::{Event, Key, Press};
use laurus_render::{Exposure, Grading, Lens, Shutter, View};
use laurus_scene::{
    Between, Id, Known, Lamp, Place, Prefabs, Registry, Resting, Scene, Sky, Whole,
};
use laurus_script::{Faults, Scripts};

use super::{Cutscene, SaidIn, filmed, filmed_at, lines_at, lines_said};
use crate::{
    cuts::{Cuts, Looking},
    game::{Bound, Game, STEP, Taped},
    motion::{Motion, Rigs},
    person::ON_FOOT,
    roots::Roots,
    sound::{SentTo, Sound, Sounds},
    voices::tests::{Folder, a_tone, asked},
    watch::Watcher,
};

const RATES: [u32; 3] = [30, 60, 144];
const SECONDS_WATCHED: u32 = 6;
const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const FRAMES_LOOKED_AT: u32 = 60 * 5;
const SCRIPT: &str = r#"
fn told(what, with_it) { let notes = find("notes"); notes.words.says += what + " "; }
fn ends(what) { let notes = find("notes"); notes.words.says += "over:" + what.id + " "; }
"#;
const ARRIVAL: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 30

[entities.arrival]
cutscene = { plays = true, lasts = 4 }
script = { file = "a.rhai" }

[entities.near]
parent = "arrival"
place = { at = [0, 2, 10] }
view = { field = 40, stops = 10 }
shot = {}

[entities.far]
parent = "arrival"
place = { at = [10, 2, 0], bearing = 90 }
view = { field = 60, stops = 12 }
shot = { begins = 2, eases_over = 1 }

[entities.lights-up]
parent = "arrival"
lane = { of = "lamp", sets = "lamp.lumens", keys = "0.5 100\n2.5 900 in-out\n3.5 300" }

[entities.dusk]
parent = "arrival"
lane = { sets = "sky.sun_height", keys = "1 30\n3 5" }

[entities.rises]
parent = "arrival"
lane = { of = "crate", sets = "place.at", keys = "0 0 0 0\n3 0 6 0 in" }

[entities.hums]
parent = "arrival"
cue = { begins = 1, lasts = 1, of = "engine" }

[entities.birds-sing]
parent = "arrival"
cue = { begins = 2.5, of = "birds", goes_on = true }

[entities.wind-blows]
parent = "arrival"
cue = { begins = 3, of = "gust" }

[entities.first]
parent = "arrival"
prompt = { begins = 0, tells = "first" }

[entities.then]
parent = "arrival"
prompt = { begins = 2.2, tells = "then" }

[entities.last]
parent = "arrival"
prompt = { begins = 4, tells = "last", to = "arrival" }

[entities.hello]
parent = "arrival"
line = { begins = 1, lasts = 1.5, says = "Hello there." }

[entities.sign]
parent = "arrival"
line = { begins = 2, lasts = 1, key = "sign", says = "To the harbour", always = true }

[entities.lamp]
lamp = { lumens = 5 }

[entities.crate]
place = {}

[entities.engine]
sound = { file = "engine.ogg", plays = false }

[entities.birds]
sound = { file = "birds.ogg", plays = false, loops = true }

[entities.gust]
sound = { file = "gust.ogg", plays = false }

[entities.notes]
words = {}
"#;

fn id(id: &str) -> Id {
    Id::new(id).expect("an id")
}

pub fn read(text: &str) -> Scene {
    Scene::read(text, Game::default().registry()).expect("a scene")
}

fn begun(scene: &Scene) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", SCRIPT)
        .expect("a script");
    game.begin(scene).expect("a scene");

    game
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(name))
        .expect("it is known")
}

fn part<T: Component + Clone>(game: &Game, name: &str) -> T {
    game.world
        .get::<T>(entity(game, name))
        .expect("the part is there")
        .clone()
}

fn snapshot(game: &mut Game) -> Scene {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    game.world
        .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
}

fn told(game: &Game) -> String {
    part::<Words>(game, "notes").says
}

fn steps(game: &mut Game, count: u32) {
    for _ in 0..count {
        game.advance(STEP);
    }
}

fn hears(game: &mut Game, key: Key, press: Press) {
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key { key, press });
}

fn taped_at(scene: &Scene, frames_a_second: u32) -> (Game, Vec<Taped>) {
    let mut game = begun(scene);

    game.record();

    for _ in 0..frames_a_second * SECONDS_WATCHED {
        game.advance(Duration::from_secs(1) / frames_a_second);
    }

    let tape = game.recorded();

    (game, tape)
}

#[test]
fn a_cutscene_plays_to_the_same_snapshot_at_any_frame_rate_and_again_from_its_tape() {
    let scene = read(ARRIVAL);

    let mut ended = RATES.map(|rate| {
        let (mut played, tape) = taped_at(&scene, rate);
        let mut replayed = begun(&scene);

        for frame in &tape {
            replayed.replay(frame);
        }

        assert_eq!(snapshot(&mut played), snapshot(&mut replayed), "{rate}");

        played
    });

    let heard = ended.each_ref().map(told);
    let [slow, usual, fast] = ended.each_mut().map(snapshot);

    assert_eq!(slow, usual);
    assert_eq!(usual, fast);
    assert_eq!(heard, ["first then last over:arrival "; 3]);

    let [game, ..] = &ended;

    assert_eq!(part::<Lamp>(game, "lamp").lumens, 300.0);
    assert_eq!(part::<Place>(game, "crate").at, [0.0, 6.0, 0.0]);
    assert!(!part::<Sound>(game, "engine").plays);
    assert!(part::<Sound>(game, "birds").plays);
    assert!(!part::<Sound>(game, "gust").plays);
    assert!(!part::<Cutscene>(game, "arrival").plays);
    assert_eq!(part::<Cutscene>(game, "arrival").seconds, 0.0);
    assert!(game.world.get::<Between>(entity(game, "crate")).is_none());
}

#[test]
fn a_cutscene_skipped_at_any_moment_lands_where_its_end_would_have() {
    let scene = read(ARRIVAL);

    let mut watched = begun(&scene);

    steps(&mut watched, 300);

    let (landed, heard) = (snapshot(&mut watched), told(&watched));

    for before in (0..240).step_by(7) {
        let mut skipped = begun(&scene);

        steps(&mut skipped, before);
        hears(&mut skipped, Key::Enter, Press::Pressed);
        steps(&mut skipped, 3);

        assert_eq!(snapshot(&mut skipped), landed, "skipped after {before}");
        assert_eq!(told(&skipped), heard, "skipped after {before}");
    }
}

#[test]
fn one_that_may_not_be_skipped_goes_on_and_one_stopped_leaves_all_where_it_is() {
    let mut kept = begun(&read(
        &ARRIVAL.replace("plays = true, lasts = 4", "plays = true, skips = false"),
    ));
    let mut stopped = begun(&read(ARRIVAL));

    steps(&mut kept, 30);
    hears(&mut kept, Key::Enter, Press::Pressed);
    steps(&mut kept, 30);
    steps(&mut stopped, 90);

    let arrival = entity(&stopped, "arrival");
    let lit = part::<Lamp>(&stopped, "lamp");

    assert!(part::<Cutscene>(&kept, "arrival").seconds > 0.9);
    assert!(part::<Sound>(&stopped, "engine").plays);

    stopped
        .world
        .get_mut::<Cutscene>(arrival)
        .expect("a cutscene")
        .plays = false;
    steps(&mut stopped, 30);

    assert_eq!(part::<Lamp>(&stopped, "lamp"), lit);
    assert!(!part::<Sound>(&stopped, "engine").plays);
    assert_eq!(part::<Cutscene>(&stopped, "arrival").seconds, 0.0);
    assert_eq!(filmed(&stopped.world, None), None);
    assert_eq!(told(&stopped), "first over:arrival ");
}

#[test]
fn a_cutscene_taken_out_of_the_world_lets_go_of_all_it_held() {
    let mut game = begun(&read(ARRIVAL));

    steps(&mut game, 90);

    let arrival = entity(&game, "arrival");

    game.world.despawn(arrival);
    steps(&mut game, 5);

    assert!(!part::<Sound>(&game, "engine").plays);
    assert!(game.world.get::<Between>(entity(&game, "crate")).is_none());
    assert_eq!(filmed(&game.world, None), None);
}

#[test]
fn a_cutscene_kept_halfway_goes_on_from_there_to_the_same_end() {
    let scene = read(ARRIVAL);

    let mut watched = begun(&scene);

    steps(&mut watched, 100);

    let halfway = snapshot(&mut watched);
    let written = halfway.written(watched.registry());

    steps(&mut watched, 200);

    let mut again = begun(&read(&written));

    steps(&mut again, 1);

    let sent = again
        .world
        .get::<SentTo>(entity(&again, "engine"))
        .expect("the engine is taken up where it was");

    assert!((sent.0 - 100.0 / 60.0 + 1.0).abs() < 0.01, "{sent:?}");

    steps(&mut again, 199);

    let heard = told(&again);

    assert_eq!(
        snapshot(&mut again).entities,
        snapshot(&mut watched).entities
    );
    assert_eq!(heard, "first then last over:arrival ");
}

#[test]
fn a_cutscene_sent_elsewhere_is_taken_up_there() {
    let mut game = begun(&read(ARRIVAL));

    steps(&mut game, 90);

    let arrival = entity(&game, "arrival");
    let sends = |game: &mut Game, seconds: f64| {
        game.world
            .get_mut::<Cutscene>(arrival)
            .expect("a cutscene")
            .seconds = seconds;
        steps(game, 1);
    };

    sends(&mut game, 3.2);

    assert!(!part::<Sound>(&game, "engine").plays);
    assert!(part::<Sound>(&game, "birds").plays);
    assert!((280.0..500.0).contains(&part::<Lamp>(&game, "lamp").lumens));

    sends(&mut game, 1.2);

    assert!(part::<Sound>(&game, "engine").plays);
    assert!(!part::<Sound>(&game, "birds").plays);
}

fn seen(game: &Game, seconds: f64) -> View {
    filmed_at(&game.world, entity(game, "arrival"), seconds, None)
        .expect("a view")
        .view
}

fn is_near(found: DVec3, wanted: DVec3) -> bool {
    found.distance(wanted) < 1e-3
}

#[test]
fn shots_cut_and_ease_from_one_to_the_next_in_place_turn_field_and_exposure() {
    let game = begun(&read(ARRIVAL));

    let [first, still, halfway, last] = [0.0, 1.99, 2.5, 3.5].map(|at| seen(&game, at));

    assert_eq!(first.position, DVec3::new(0.0, 2.0, 10.0));
    assert_eq!(first, still);
    assert!(is_near(halfway.position, DVec3::new(5.0, 2.0, 5.0)));
    assert!(
        halfway
            .toward
            .distance(Vec3::new(1.0, 0.0, -1.0).normalize())
            < 1e-3
    );
    assert!((halfway.vertical_field.to_degrees() - 50.0).abs() < 1e-3);
    assert_eq!(halfway.exposure, Exposure::Held { stops: 11.0 });
    assert_eq!(last.position, DVec3::new(10.0, 2.0, 0.0));
    assert!(last.toward.distance(Vec3::X) < 1e-6);
}

#[test]
fn a_shot_eases_a_grade_by_its_numbers_and_two_tables_by_how_much_each_shows() {
    let graded = ARRIVAL
        .replace(
            "field = 40,",
            "field = 40, saturation = 0.5, table = \"dim.cube\",",
        )
        .replace(
            "field = 60,",
            "field = 60, lift = [0.1, 0, 0], vignette = 0.6, table = \"dusk.cube\", table_expects = \"logc3\",",
        );
    let game = begun(&read(&graded));

    let [first, halfway, last] = [0.0, 2.5, 3.5].map(|at| seen(&game, at).grade);
    let shares = |grading: Grading| {
        grading
            .tables
            .shares()
            .map(|(_, share)| share)
            .collect::<Vec<_>>()
    };

    assert_eq!((first.grade.saturation, last.grade.saturation), (0.5, 1.0));
    assert!((halfway.grade.saturation - 0.75).abs() < 1e-3);
    assert!((halfway.grade.lift[0] - 0.05).abs() < 1e-3);
    assert!((halfway.vignette.strength - 0.3).abs() < 1e-3);
    assert_eq!((shares(first), shares(last)), (vec![1.0], vec![1.0]));
    assert!(
        shares(halfway)
            .iter()
            .all(|share| (share - 0.5).abs() < 1e-3)
    );
    assert_eq!(shares(halfway).len(), 2);
    assert_ne!(first.tables, last.tables);
}

#[test]
fn a_shot_eases_a_lens_and_a_shutter_and_heeds_how_its_camera_turns() {
    let filmed = ARRIVAL
        .replace("field = 40,", "field = 40, aperture = 2, focus = 1,")
        .replace(
            "field = 60,",
            "field = 60, aperture = 4, focus = 4, blades = 6, shutter = 0.04,",
        );
    let game = begun(&read(&filmed));

    let [first, halfway, last] = [0.0, 2.5, 3.5].map(|at| seen(&game, at));

    assert!(
        (first.lens.radius - Lens::of(2.0, 0.024, first.vertical_field, 1.0).radius).abs() < 1e-7
    );
    assert_eq!((first.lens.focused_at, last.lens.focused_at), (1.0, 4.0));
    assert!((halfway.lens.focused_at - 1.6).abs() < 1e-3);
    assert!((halfway.lens.radius - (first.lens.radius + last.lens.radius) * 0.5).abs() < 1e-5);
    assert_eq!((first.lens.blades, last.lens.blades), (0, 6));
    assert!(!first.shutter.is_open());
    assert!((halfway.shutter.seconds - 0.02).abs() < 1e-5);
    assert_eq!(
        last.shutter,
        Shutter {
            seconds: 0.04,
            turning: 1.0
        }
    );
}

#[test]
fn a_lens_keeps_to_what_it_focuses_on_and_to_its_distance_where_that_is_gone_or_behind_it() {
    let focused_on = |id: &str| {
        let filmed = ARRIVAL.replace(
            "field = 40,",
            &format!("field = 40, aperture = 2, focus = 3, focuses_on = \"{id}\","),
        );
        let marked = format!(
            "{filmed}\n[entities.ahead]\nplace.at = [4, 1, 2]\n\n[entities.behind]\nplace.at = [0, 2, 20]\n"
        );

        seen(&begun(&read(&marked)), 0.0).lens.focused_at
    };

    assert!((focused_on("ahead") - 8.0).abs() < 1e-4);
    assert_eq!(focused_on("behind"), 3.0);
    assert_eq!(focused_on("nobody"), 3.0);
}

#[test]
fn a_lane_pulls_the_focus_of_the_view_a_shot_is_seen_from() {
    let led = ARRIVAL
        .replace("field = 40,", "field = 40, aperture = 2,")
        .replace(
            "[entities.lights-up]",
            "[entities.pulls]\nparent = \"arrival\"\nlane = { of = \"near\", sets = \"view.focus\", keys = \"0 2\\n1 6\" }\n\n[entities.lights-up]",
        );
    let mut game = begun(&read(&led));

    steps(&mut game, 30);

    let halfway = seen(&game, 0.5).lens.focused_at;

    assert!((halfway - 4.0).abs() < 0.1, "{halfway}");
}

#[test]
fn a_lane_leads_the_grade_of_the_view_a_shot_is_seen_from() {
    let led = ARRIVAL.replace(
        "[entities.lights-up]",
        "[entities.pales]\nparent = \"arrival\"\nlane = { of = \"near\", sets = \"view.saturation\", keys = \"0 1\\n1 0\" }\n\n[entities.lights-up]",
    );
    let mut game = begun(&read(&led));

    steps(&mut game, 30);

    let halfway = seen(&game, 0.5).grade.grade.saturation;

    steps(&mut game, 45);

    assert!((halfway - 0.5).abs() < 0.02, "{halfway}");
    assert_eq!(seen(&game, 1.25).grade.grade.saturation, 0.0);
}

#[test]
fn a_view_of_a_flat_scene_shows_its_own_height_or_the_scenes_and_eases_from_one_to_the_other() {
    let flat = ARRIVAL
        .replace("field = 60", "high = 40, field = 60")
        .replace("[sky]", "[flat]\nhigh = 10\n\n[sky]");
    let game = begun(&read(&flat));
    let round = begun(&read(
        &ARRIVAL.replace("field = 60", "high = 40, field = 60"),
    ));

    let [first, halfway, last] = [0.0, 2.5, 3.5].map(|at| seen(&game, at));
    let high = |view: View| view.flat.expect("it is flat").high;

    assert_eq!((high(first), high(last)), (10.0, 40.0));
    assert!((high(halfway) - 20.0).abs() < 1e-3, "{halfway:?}");
    assert_eq!((last.toward, last.up), (Vec3::NEG_Z, Vec3::Y));
    assert_eq!(seen(&round, 3.5).flat, None);
}

#[test]
fn the_view_is_the_same_however_long_the_frames_are_and_goes_back_to_who_plays() {
    let scene = read(&ARRIVAL.replace("lasts = 4", "lasts = 4, comes_back_over = 1"));
    let eye = View {
        position: DVec3::new(0.0, 50.0, 0.0),
        ..seen(&begun(&scene), 0.0)
    };

    let shown = |frames_a_second: u32| {
        let mut game = begun(&scene);

        for _ in 0..frames_a_second * 5 / 2 {
            game.advance(Duration::from_secs(1) / frames_a_second);
        }

        filmed(&game.world, Some(eye))
            .expect("a view")
            .view
            .position
    };
    let game = begun(&scene);
    let at = |seconds: f64| {
        filmed_at(&game.world, entity(&game, "arrival"), seconds, Some(eye))
            .expect("a view")
            .view
    };

    let [slow, usual, fast] = RATES.map(shown);

    assert!(slow.distance(usual) < 0.05, "{slow} {usual}");
    assert!(usual.distance(fast) < 0.05, "{usual} {fast}");
    assert_eq!(at(3.0).position, DVec3::new(10.0, 2.0, 0.0));
    assert!(is_near(at(3.5).position, DVec3::new(5.0, 26.0, 0.0)));
    assert!(is_near(at(4.0).position, eye.position));
}

fn jumps_of(text: &str) -> Vec<f64> {
    let mut game = begun(&read(text));
    let mut cuts = Cuts::default();
    let eye = View {
        position: DVec3::new(0.0, 2.0, 11.0),
        ..seen(&game, 0.0)
    };

    (1..=FRAMES_LOOKED_AT)
        .filter(|_| {
            game.advance(A_FRAME);

            let filmed = filmed(&game.world, Some(eye));
            let looking = Looking {
                through: None,
                take: filmed.map(|filmed| filmed.take),
                from: filmed.map_or(eye, |filmed| filmed.view).position,
                times_it_cut: 0,
                goes_over: false,
                times_broken_off: 0,
            };

            cuts.is_one_to(looking, A_FRAME)
        })
        .map(|frame| f64::from(frame) * A_FRAME.as_secs_f64())
        .collect()
}

#[test]
fn a_shot_that_cuts_is_a_jump_however_near_it_stands_and_one_that_eases_or_is_led_is_none() {
    let near = ARRIVAL.replace("at = [10, 2, 0], bearing = 90", "at = [0, 2, 9]");
    let cut = near.replace("eases_over = 1", "eases_over = 0");
    let of_one_view = cut
        .replace("shot = {}", "shot = { from = \"lamp\" }")
        .replace(
            "shot = { begins = 2,",
            "shot = { from = \"lamp\", begins = 2,",
        )
        .replace(
            "[entities.lamp]",
            "[entities.lamp]\nview = {}\nplace = { at = [0, 2, 10] }",
        );
    let eased = near
        .replace("shot = {}", "shot = { eases_over = 0.5 }")
        .replace("lasts = 4", "lasts = 4, comes_back_over = 1");
    let led = eased.replace(
        "shot = { eases_over = 0.5 }",
        "shot = { eases_over = 0.5, along = \"sweep\" }",
    ) + r#"
[entities.sweep]
dolly = {}

[entities.from-here]
parent = "sweep"
place = { at = [0, 2, 10] }
point = {}

[entities.to-there]
parent = "sweep"
place = { at = [30, 4, 10] }
point = { rank = 1 }
"#;

    let [cuts, of_one_view, eased, led] =
        [&cut, &of_one_view, &eased, &led].map(|text| jumps_of(text));

    assert_eq!(cuts.len(), 2, "{cuts:?}");
    assert!((cuts[0] - 2.0).abs() < 0.05, "{cuts:?}");
    assert!((cuts[1] - 4.0).abs() < 0.05, "{cuts:?}");
    assert_eq!(of_one_view, cuts);
    assert_eq!(eased, [0.0; 0]);
    assert_eq!(led, [0.0; 0]);
}

#[test]
fn a_camera_is_led_along_a_dolly_facing_along_it_or_keeping_its_face_to_someone() {
    let scene = r#"laurus = "scene"
version = 1

[entities.arrival]
cutscene = { plays = true }

[entities.along]
parent = "arrival"
shot = { along = "track", eases = "linear", faces_along = true }

[entities.back]
parent = "arrival"
view = { field = 30 }
shot = { begins = 5, along = "track", leaves_at = 1, comes_to = 0.5, eases = "linear", sees = "crate" }

[entities.crate]
place = { at = [5, 1, -20] }

[entities.track]
place = { at = [0, 1, 0] }
dolly = {}

[entities.a]
parent = "track"
place = {}
point = { rank = 1 }

[entities.b]
parent = "track"
place = { at = [10, 0, 0] }
point = { rank = 2 }
"#;
    let game = begun(&read(scene));

    let [left, halfway, back] = [0.0, 2.5, 5.0].map(|at| seen(&game, at));

    assert_eq!(left.position, DVec3::Y);
    assert!(is_near(halfway.position, DVec3::new(5.0, 1.0, 0.0)));
    assert!(halfway.toward.distance(Vec3::X) < 1e-6);
    assert!(is_near(back.position, DVec3::new(10.0, 1.0, 0.0)));
    assert!(is_near(
        seen(&game, 10.0).position,
        DVec3::new(5.0, 1.0, 0.0)
    ));
    assert!(seen(&game, 10.0).toward.distance(Vec3::NEG_Z) < 1e-3);
    assert!((back.vertical_field.to_degrees() - 30.0).abs() < 1e-3);
}

#[test]
fn who_plays_is_held_still_while_a_cutscene_says_so() {
    let scene = |holds: bool| {
        read(&format!(
            r#"laurus = "scene"
version = 1

[entities.floor]
place = {{ at = [0, -0.5, 0] }}
solid = {{ size = [100, 1, 100] }}

[entities.someone]
place = {{}}
walker = {{}}
person = {{ is_played = true }}

[entities.eyes]
parent = "someone"
place = {{ at = [0, 1.6, 0] }}
view = {{}}

[entities.arrival]
cutscene = {{ plays = true, lasts = 1, holds = {holds} }}
"#
        ))
    };
    let walks = |holds: bool| {
        let mut game = begun(&scene(holds));

        hears(&mut game, Key::KeyW, Press::Pressed);
        steps(&mut game, 50);

        let during = part::<Place>(&game, "someone").at;

        hears(&mut game, Key::KeyW, Press::Released);
        steps(&mut game, 30);
        hears(&mut game, Key::KeyW, Press::Pressed);
        steps(&mut game, 30);

        let after = part::<Place>(&game, "someone").at;

        assert!(game.world.resource::<Bound>().0.is_in(ON_FOOT));

        [during, after].map(|at| -at[2])
    };

    let [held, freed] = walks(true);
    let [free, _] = walks(false);

    assert!(held < 0.1, "{held}");
    assert!(freed > 0.3, "{freed}");
    assert!(free > 0.8, "{free}");
}

fn who_goes_and_turns() -> Rig {
    let rows = rows_of(&Affine3A::IDENTITY);
    let clip = |name: &str, seconds: f32, ends_at: Vec3, turned: f32| Clip {
        name: name.to_owned(),
        seconds,
        tracks: vec![
            Track {
                joint: 0,
                between: Goes::Straight,
                seconds: vec![0.0, seconds],
                keys: Keys::Places(vec![[0.0; 3], ends_at.to_array()]),
            },
            Track {
                joint: 0,
                between: Goes::Straight,
                seconds: vec![0.0, seconds],
                keys: Keys::Turns(vec![
                    Quat::IDENTITY.to_array(),
                    Quat::from_rotation_y(turned).to_array(),
                ]),
            },
        ],
        weighings: Vec::new(),
        turnings: Vec::new(),
        swappings: Vec::new(),
    };

    Rig {
        joints: vec![Joint {
            name: "hips".to_owned(),
            under: None,
            rows,
        }],
        skins: vec![Skin {
            joints: vec![0],
            into_the_joints: vec![rows],
        }],
        clips: vec![
            clip("walk", 0.8, Vec3::Z * 1.2, 0.0),
            clip("turn", 1.0, Vec3::ZERO, FRAC_PI_2),
            clip("stand", 2.0, Vec3::ZERO, 0.0),
        ],
        morphs: Vec::new(),
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
    }
}

pub const WALKS: &str = r#"laurus = "scene"
version = 1

[entities.arrival]
cutscene = { plays = true, lasts = 4.9999 }

[entities.goes]
parent = "arrival"
act = { begins = 0.33, of = "guard", clip = "walk" }

[entities.turns]
parent = "arrival"
act = { begins = 2.13, of = "guard", clip = "turn", loops = false }

[entities.goes-on]
parent = "arrival"
act = { begins = 3.4, of = "guard", clip = "walk", pace = 0.5, blends_over = 0.4 }

[entities.guard]
place = { at = [1, 0, 2], bearing = 30, scale = 2 }
model = { file = "guard.glb" }
motion = { clip = "stand", carries = "hips" }
"#;

pub fn walking(scene: &Scene) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("guard.glb", &mut Arc::new(who_goes_and_turns()));
    game.begin(scene).expect("a scene");

    game
}

pub fn is_the_same(one: &Game, other: &Game, metres: f64) -> bool {
    let [one_at, other_at] = [one, other].map(|game| part::<Place>(game, "guard"));
    let [one_does, other_does] = [one, other].map(|game| part::<Motion>(game, "guard"));

    let apart = DVec3::from(one_at.at).distance(DVec3::from(other_at.at));

    apart <= metres
        && (one_at.bearing - other_at.bearing).abs() < 1e-3
        && one_does.clip == other_does.clip
        && one_does.plays == other_does.plays
        && (one_does.seconds - other_does.seconds).abs() < 1e-3
}

#[test]
fn a_figure_goes_as_far_as_its_acts_carry_it_at_any_frame_rate_and_skipped_at_any_moment() {
    let scene = read(WALKS);

    let watched = RATES.map(|rate| {
        let mut game = walking(&scene);

        for _ in 0..rate * 6 {
            game.advance(Duration::from_secs(1) / rate);
        }

        game
    });
    let mut landed = walking(&scene);

    steps(&mut landed, 300);

    let place = part::<Place>(&landed, "guard");
    let first = 1.2 * (2.13 - 0.33) / 0.8 * 2.0;
    let second = 1.2 * (5.0 - 3.4) * 0.5 / 0.8 * 2.0;
    let gone = DVec3::from(place.at).distance(DVec3::new(1.0, 0.0, 2.0));

    assert!(
        (gone - f64::hypot(first, second)).abs() < 0.03,
        "{gone} {first} {second}"
    );
    assert!((place.bearing - -60.0).abs() < 1e-3, "{place:?}");
    assert!(
        is_the_same(&watched[0], &watched[1], 1e-3),
        "{:?} {:?}",
        part::<Motion>(&watched[0], "guard"),
        part::<Motion>(&watched[1], "guard")
    );
    assert!(is_the_same(&watched[1], &watched[2], 1e-3));

    for before in (1..300).step_by(23) {
        let mut skipped = walking(&scene);

        steps(&mut skipped, before);
        hears(&mut skipped, Key::Enter, Press::Pressed);
        steps(&mut skipped, 1);

        assert!(
            is_the_same(&skipped, &landed, 1e-3),
            "skipped after {before}: {:?} {place:?} {:?} {:?}",
            part::<Place>(&skipped, "guard"),
            part::<Motion>(&skipped, "guard"),
            part::<Motion>(&landed, "guard")
        );
    }
}

#[test]
fn a_figure_whose_cutscene_is_kept_halfway_is_carried_on_to_the_same_place() {
    let mut watched = walking(&read(WALKS));

    steps(&mut watched, 80);

    let halfway = snapshot(&mut watched).written(watched.registry());

    let mut again = walking(&read(&halfway));

    steps(&mut watched, 240);
    steps(&mut again, 240);

    assert!(is_the_same(&watched, &again, 2e-2));
}

#[test]
fn lines_are_shown_while_they_last_by_their_words_where_no_table_has_their_key() {
    let mut game = begun(&read(ARRIVAL));

    let arrival = entity(&game, "arrival");
    let says = |seconds: f64| {
        lines_at(&game.world, arrival, seconds)
            .into_iter()
            .map(|SaidIn { says, always }| (says, always))
            .collect::<Vec<_>>()
    };
    let hello = ("Hello there.".to_owned(), false);
    let sign = ("To the harbour".to_owned(), true);

    assert_eq!(says(0.9), []);
    assert_eq!(says(1.0), std::slice::from_ref(&hello));
    assert_eq!(says(2.2), [hello, sign]);
    assert_eq!(says(3.0), []);

    steps(&mut game, 70);

    assert_eq!(lines_said(&game.world).len(), 1);

    steps(&mut game, 300);

    assert_eq!(lines_said(&game.world), []);
}

#[test]
fn a_line_is_said_in_the_language_the_game_speaks() {
    let mut game = begun(&read(ARRIVAL));
    let table = |text: &str| {
        Vocabulary::read(&format!("laurus = \"words\"\nversion = 1\n\n{text}\n")).expect("a table")
    };
    let tongue = |language, text| Tongue {
        language,
        of_the_game: vec![Arc::new(table(text))],
        of_the_engine: None,
    };
    let speech = Speech::of(
        vec![
            tongue("en", "sign = \"To the harbour\""),
            tongue("pl", "sign = \"Do portu\""),
        ],
        None,
        [].into(),
    );

    let mut says = |language| {
        game.world.insert_resource(speech.speaking(Some(language)));

        lines_at(&game.world, entity(&game, "arrival"), 2.8)
            .into_iter()
            .map(|line| line.says)
            .collect::<Vec<_>>()
    };

    assert_eq!(says("pl"), ["Do portu"]);
    assert_eq!(says("en"), ["To the harbour"]);
}

#[test]
fn a_prefab_that_holds_a_cutscene_plays_apart_wherever_it_is_placed() {
    let street = r#"laurus = "scene"
version = 1

[entities.left]
from = "arrival"

[entities.right]
from = "arrival"

[entities."right/arrival"]
cutscene = { plays = false }
"#;
    let mut prefabs = Prefabs::default();

    prefabs.keep("arrival".to_owned(), read(ARRIVAL));

    let unfolded = prefabs.unfolded(&read(street), 1000).expect("it unfolds");
    let mut game = begun(&unfolded.scene);

    steps(&mut game, 300);

    assert_eq!(part::<Lamp>(&game, "left/lamp").lumens, 300.0);
    assert_eq!(part::<Lamp>(&game, "right/lamp").lumens, 5.0);

    let right = entity(&game, "right/arrival");

    game.world
        .get_mut::<Cutscene>(right)
        .expect("a cutscene")
        .plays = true;
    steps(&mut game, 300);

    assert_eq!(part::<Lamp>(&game, "right/lamp").lumens, 300.0);
}

#[test]
fn keys_that_cannot_be_read_refuse_the_scene_with_the_line_that_is_wrong() {
    let broken = ARRIVAL.replace("2.5 900 in-out", "2.5 900 slowly");

    let refused = Scene::read(&broken, Game::default().registry()).expect_err("a refusal");
    let said = format!("{refused} {refused:?}");

    assert!(said.contains("NotAWay { line: 2 }"), "{said}");
}

#[test]
fn a_lane_that_names_nothing_there_is_left_out_and_the_rest_plays() {
    let broken = ARRIVAL
        .replace(
            "of = \"lamp\", sets = \"lamp.lumens\"",
            "of = \"lamp\", sets = \"lamp.nothing\"",
        )
        .replace("of = \"engine\"", "of = \"no-one\"");

    let mut game = begun(&read(&broken));

    steps(&mut game, 300);

    let mut skies = game.world.query::<(&Sky, &Whole)>();

    assert_eq!(skies.single(&game.world).expect("a sky").0.sun_height, 5.0);
    assert_eq!(part::<Lamp>(&game, "lamp").lumens, 5.0);
    assert_eq!(part::<Place>(&game, "crate").at, [0.0, 6.0, 0.0]);
}

const BARKS: &str = r#"laurus = "scene"
version = 1

[entities.arrival]
cutscene = { plays = true, lasts = 4 }

[entities.first-bark]
parent = "arrival"
cue = { begins = 0.5, lasts = 1, of = "dog" }

[entities.second-bark]
parent = "arrival"
cue = { begins = 2, of = "dog" }

[entities.crickets]
parent = "arrival"
cue = { begins = 1, of = "field", goes_on = true }

[entities.dog]
place = {}
sound = { file = "one.wav\ntwo.wav\nthree.wav", plays = false, loops = true, volume_strays = 3 }

[entities.field]
place = {}
sound = { file = "one.wav\ntwo.wav", plays = false, loops = true }
"#;

struct Barking {
    game: Game,
    sounds: Sounds,
}

impl Barking {
    fn begun() -> Self {
        let roots = Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""));
        let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

        for (file, hundredths) in [("one.wav", 30), ("two.wav", 45), ("three.wav", 38)] {
            let clip = laurus_audio::Clip::of(8000, 1, vec![0.0; 80 * hundredths]);

            sounds.lends(file, &Piece::Clip(Arc::new(clip.expect("a clip"))));
        }

        Self {
            game: begun(&read(BARKS)),
            sounds,
        }
    }

    fn steps(&mut self, count: u32) {
        for _ in 0..count {
            steps(&mut self.game, 1);
            self.sounds.counts(&mut self.game.world, STEP);
        }
    }

    fn turn(&self, of: &str) -> u32 {
        part::<Sound>(&self.game, of).turn
    }

    fn heard(&self, of: &str) -> Option<String> {
        self.sounds.playing_of(entity(&self.game, of))
    }
}

#[test]
fn a_cutscene_skipped_at_any_moment_leaves_a_sound_of_several_files_at_the_turn_it_would_have() {
    let mut watched = Barking::begun();

    watched.steps(260);

    for before in (0..230).step_by(11) {
        let mut skipped = Barking::begun();

        skipped.steps(before);
        hears(&mut skipped.game, Key::Enter, Press::Pressed);
        skipped.steps(3);
        skipped.steps(260 - 243);

        assert_eq!(
            part::<Sound>(&skipped.game, "dog"),
            part::<Sound>(&watched.game, "dog"),
            "skipped after {before}"
        );
        assert!(part::<Sound>(&skipped.game, "field").plays);
    }

    assert_eq!(watched.turn("dog"), 2);
}

#[test]
fn a_cutscene_taken_up_halfway_is_heard_in_the_files_it_would_have_been() {
    let mut watched = Barking::begun();

    watched.steps(80);

    let halfway = snapshot(&mut watched.game).written(watched.game.registry());
    let mut again = Barking::begun();

    again.game = begun(&read(&halfway));
    watched.steps(1);
    again.steps(1);

    for _ in 0..100 {
        watched.steps(1);
        again.steps(1);

        assert_eq!(watched.heard("dog"), again.heard("dog"));
        assert_eq!(watched.turn("field"), again.turn("field"));
        assert_eq!(watched.heard("field"), again.heard("field"));
    }

    assert!(watched.turn("field") > 1);
}

const TWO_LINES: &str = r#"laurus = "scene"
version = 1

[entities.arrival]
cutscene = { plays = true, lasts = 3 }

[entities.greets]
parent = "arrival"
cue = { begins = 0.5, lasts = 0.5, of = "guard" }

[entities.asks]
parent = "arrival"
cue = { begins = 1.5, lasts = 0.5, of = "guard" }

[entities.guard]
place = {}
sound = { file = "one.wav\ntwo.wav", plays = false }
"#;

struct Said {
    game: Game,
    sounds: Sounds,
    _folder: Folder,
}

impl Said {
    fn in_language(scene: &Scene, language: Option<&'static str>) -> Self {
        let folder = Folder::holding([
            ("one.wav", a_tone(0.5, 300.0)),
            ("two.wav", a_tone(0.5, 300.0)),
            ("one.de.wav", a_tone(0.8, 300.0)),
            ("two.de.wav", a_tone(0.8, 300.0)),
            ("one.fr.wav", a_tone(0.2, 300.0)),
            ("two.fr.wav", a_tone(0.2, 300.0)),
        ]);
        let roots = folder.roots();

        let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));
        let mut game = begun(scene);

        sounds.is_heard_in(asked(language));
        sounds.bring(&["one.wav".to_owned(), "two.wav".to_owned()].into());
        game.world.insert_resource(asked(language));

        Self {
            game,
            sounds,
            _folder: folder,
        }
    }

    fn goes_on_for(&mut self, seconds: f64, frames_a_second: u32) {
        let frame = Duration::from_secs(1) / frames_a_second;

        for _ in 0..(seconds * f64::from(frames_a_second)).round() as u32 {
            self.game.advance(frame);
            self.sounds.counts(&mut self.game.world, frame);
        }
    }

    fn ends_as(mut self, frames_a_second: u32) -> Scene {
        self.goes_on_for(4.0, frames_a_second);

        snapshot(&mut self.game)
    }
}

#[test]
fn a_cutscene_leaves_all_as_it_would_whatever_its_lines_are_said_in() {
    let scene = read(TWO_LINES);

    let as_made = Said::in_language(&scene, None).ends_as(60);

    for frames_a_second in RATES {
        for language in [None, Some("de"), Some("fr")] {
            let said = Said::in_language(&scene, language).ends_as(frames_a_second);

            assert_eq!(said, as_made, "{language:?} at {frames_a_second}");
        }
    }

    let mut said = Said::in_language(&scene, Some("de"));

    said.goes_on_for(4.0, 60);

    assert_eq!(part::<Sound>(&said.game, "guard").turn, 2);
    assert!(!part::<Sound>(&said.game, "guard").plays);
}

#[test]
fn a_save_made_in_the_middle_of_a_line_comes_back_to_the_same_end_in_another_language() {
    let scene = read(TWO_LINES);

    let as_made = Said::in_language(&scene, None).ends_as(60);

    for frames_a_second in RATES {
        for [saved_in, opened_in] in [
            [Some("de"), None],
            [None, Some("de")],
            [Some("fr"), Some("de")],
        ] {
            let mut saved = Said::in_language(&scene, saved_in);

            saved.goes_on_for(1.75, frames_a_second);

            let halfway = snapshot(&mut saved.game).written(saved.game.registry());
            let opened = Said::in_language(&read(&halfway), opened_in).ends_as(frames_a_second);

            assert_eq!(opened, as_made, "{saved_in:?} {opened_in:?}");
        }
    }
}

#[test]
fn a_cutscene_at_rest_stands_still_and_goes_on_from_there_to_the_same_end() {
    let scene = read(ARRIVAL);

    let mut watched = begun(&scene);
    let mut rested = begun(&scene);

    let arrival = entity(&rested, "arrival");

    steps(&mut watched, 300);
    steps(&mut rested, 100);
    rested.world.entity_mut(arrival).insert(Resting::default());
    steps(&mut rested, 1);

    let before = (part::<Place>(&rested, "crate"), told(&rested));

    steps(&mut rested, 120);

    let meanwhile = (part::<Place>(&rested, "crate"), told(&rested));

    rested.world.entity_mut(arrival).remove::<Resting>();
    steps(&mut rested, 200);

    assert_eq!(meanwhile, before);
    assert_eq!(told(&rested), told(&watched));
    assert_eq!(
        snapshot(&mut rested).entities,
        snapshot(&mut watched).entities
    );
}

#[test]
fn a_lane_swung_past_its_keys_goes_on_past_them_within_what_its_field_holds() {
    let swung = ARRIVAL
        .replace(
            "keys = \"0.5 100\\n2.5 900 in-out\\n3.5 300\"",
            "keys = \"0 100 bend 0.5 -2 0.5 -2\\n1 900\"",
        )
        .replace(
            "keys = \"0 0 0 0\\n3 0 6 0 in\"",
            "keys = \"0 0 0 0 bend 0.5 2 0.5 2\\n1 0 8 0\"",
        );
    let mut game = begun(&read(&swung));

    steps(&mut game, 30);

    assert_eq!(part::<Lamp>(&game, "lamp").lumens, 0.0);
    assert!((part::<Place>(&game, "crate").at[1] - 13.0).abs() < 1e-3);
}
