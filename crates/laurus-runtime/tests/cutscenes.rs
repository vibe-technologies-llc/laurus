use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use bevy_ecs::component::Component;
use glam::DVec3;
use laurus_render::Area;
use laurus_runtime::{Event, Game, Key, Moment, Motion, Press, Scenario, Size, Stage};
use laurus_scene::{Id, Known, Lamp, Place, Scene};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
    telling::a_hum,
};

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const SECONDS_WATCHED: u32 = 16;
const SAMPLES_A_SECOND: u32 = 48_000;
const ENTER: fn(Press) -> Event = |press| Event::Key {
    key: Key::Enter,
    press,
};

fn arrival() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/arrival.toml")
}

fn id(id: &str) -> Id {
    Id::new(id).expect("an id")
}

fn part<T: Component + Clone>(stage: &Stage, name: &str) -> T {
    let world = &stage.game.world;
    let entity = world.resource::<Known>().entity(&id(name));

    world
        .get::<T>(entity.expect("it is known"))
        .expect("the part is there")
        .clone()
}

fn metres_between(one: &Place, other: &Place) -> f64 {
    DVec3::from(one.at).distance(DVec3::from(other.at))
}

#[test]
fn the_arrival_ends_as_one_snapshot_at_every_frame_rate_and_wherever_it_is_skipped() {
    let scratch = Scratch::with_a_scene();
    let open = || {
        Scenario::open(&arrival(), &scratch.folders(), Game::default()).expect("the arrival plays")
    };
    let watched = |frames_a_second: u32| {
        let mut played = open();

        played.game.record();

        for _ in 0..frames_a_second * SECONDS_WATCHED {
            played.advance(Duration::from_secs(1) / frames_a_second, &[]);
        }

        let tape = played.game.recorded();
        let mut replayed = open();

        replayed.replay(&tape);

        assert_eq!(
            played.snapshot(),
            replayed.snapshot(),
            "{frames_a_second} frames a second"
        );

        played.snapshot()
    };
    let skipped = |after: u32| {
        let mut played = open();

        for _ in 0..after {
            played.advance(A_FRAME, &[]);
        }

        played.advance(A_FRAME, &[ENTER(Press::Pressed)]);
        played.advance(A_FRAME, &[ENTER(Press::Released)]);

        played.snapshot()
    };

    let [slow, usual, fast]: [Scene; 3] = [30, 60, 144].map(watched);

    let lamp = usual.entities[&id("light")].part::<Lamp>().expect("a lamp");

    assert_eq!(lamp.lumens, 900.0);
    assert_eq!(slow, usual);
    assert_eq!(usual, fast);

    for after in [1, 100, 333, 540, 880] {
        assert_eq!(skipped(after), usual, "skipped after {after} frames");
    }
}

#[test]
fn a_scene_opens_where_its_own_views_stand_and_not_where_a_shot_is_seen_from() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let mut stage = Stage::open(&gpu, &arrival(), &scratch.folders(), Game::default())
        .expect("the arrival plays");

    let names: Vec<String> = stage.views().into_iter().map(|named| named.name).collect();

    assert_eq!(
        names[..3],
        ["Beside the fire", "And away", "Beside him"].map(str::to_owned)
    );
}

#[test]
fn a_cutscene_saved_as_it_plays_comes_back_to_the_same_moment_and_the_same_end() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = id("halfway");

    let mut stage = Stage::open(&gpu, &arrival(), &scratch.folders(), Game::default())
        .expect("the arrival plays");

    stage.wait_for_what_is_coming();
    stage.play_for(Duration::from_millis(3100));
    stage.save(&slot, None).expect("it is being saved");

    let halfway = part::<Place>(&stage, "figure");

    stage.play_for(Duration::from_secs(13));

    let watched = part::<Place>(&stage, "figure");

    stage.load(&slot, Game::default()).expect("it comes back");
    stage.wait_for_what_is_coming();

    let again = part::<Place>(&stage, "figure");

    stage.play_for(Duration::from_secs(13));

    let landed = part::<Place>(&stage, "figure");

    assert!(
        (halfway.at[2] - (-6.5 + 0.9 * 3.1)).abs() < 0.05,
        "{halfway:?}"
    );
    assert!(metres_between(&halfway, &again) < 0.03, "{again:?}");
    assert!(
        (watched.at[2] - (-6.5 + 0.9 * 7.0)).abs() < 1e-2,
        "{watched:?}"
    );
    assert!(metres_between(&watched, &landed) < 0.03, "{landed:?}");
    assert!((watched.bearing - landed.bearing).abs() < 1e-2);
    assert_eq!(part::<Motion>(&stage, "figure").clip, "stand");
}

#[test]
fn an_edited_scene_stands_as_a_cutscene_has_it_at_a_moment_and_is_put_back_as_it_is_written() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let at = |seconds: f64| {
        Some(Moment {
            cutscene: id("arrival"),
            seconds,
            goes: false,
            is_looked_through: true,
        })
    };

    let mut stage = Stage::open_to_edit(&gpu, &arrival(), &scratch.folders(), Game::default())
        .expect("the arrival is edited");

    stage.wait_for_what_is_coming();

    let eye = stage.view(None).expect("a view");
    let written = stage.written().expect("a scene").clone();
    let stands = |stage: &mut Stage, moment: Option<Moment>| {
        stage.stands_at_a_moment(moment);
        stage.advance(A_FRAME);
        stage.advance(A_FRAME);

        (
            part::<Place>(stage, "figure"),
            part::<Motion>(stage, "figure"),
            part::<Lamp>(stage, "light").lumens,
            stage.filmed_at_the_moment(eye),
        )
    };

    let before = stands(&mut stage, None);
    let walking = stands(&mut stage, at(2.25));
    let turned = stands(&mut stage, at(14.9));
    let again = stands(&mut stage, at(2.25));

    assert!(before.3.is_none());
    assert_eq!(walking.1.clip, "walk");
    assert!((walking.1.seconds - 0.25).abs() < 1e-4, "{walking:?}");
    assert!((walking.0.at[2] - (-6.5 + 0.9 * 2.25)).abs() < 1e-3);
    assert_eq!(turned.1.clip, "stand");
    assert!((turned.0.bearing - -90.0).abs() < 0.1, "{turned:?}");
    assert!((turned.2 - 900.0).abs() < 1.0);
    assert!(turned.3.expect("a view").position.distance(eye.position) < 0.1);
    assert_eq!(walking, again);

    let mut changed = written.clone();

    let lit = changed.entities.get_mut(&id("light")).expect("a light");

    lit.put(&Lamp {
        kelvin: 3000.0,
        ..lit.part::<Lamp>().expect("a lamp")
    });
    stage
        .change(&changed, &BTreeSet::from([id("light")]), false)
        .expect("it is changed");

    let still_there = stands(&mut stage, at(14.9));

    assert_eq!(part::<Lamp>(&stage, "light").kelvin, 3000.0);
    assert_eq!(still_there.2, turned.2);

    let after = stands(&mut stage, None);

    assert_eq!(
        (&after.0, &after.1, after.2),
        (&before.0, &before.1, before.2)
    );
}

#[test]
fn what_is_cued_is_measured_and_its_subtitles_are_shown_at_the_moment() {
    const SPEAKS: &str = "laurus = \"scene\"
version = 1

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}

[entities.voice]
place.at = [0.0, 1.0, 2.0]
sound = { file = \"voice.wav\", plays = false, pitch = 2.0 }

[entities.tells]
cutscene = { lasts = 10.0 }

[entities.speaks]
parent = \"tells\"
cue = { begins = 4.0, of = \"voice\" }
";
    const SAYS: &str =
        "WEBVTT\n\n00:00.000 --> 00:01.000\nCome\n\n00:01.000 --> 00:03.000\nnearer\n";

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = scratch.path("speaks.toml");

    fs::write(&scene, SPEAKS).expect("a scene");
    fs::write(scratch.path("voice.wav"), a_hum(2 * SAMPLES_A_SECOND)).expect("a voice");
    fs::write(scratch.path("voice.vtt"), SAYS).expect("subtitles");

    let mut stage = Stage::open_to_edit(&gpu, &scene, &scratch.folders(), Game::default())
        .expect("it is edited");
    let files = BTreeSet::from(["voice.wav".to_owned(), "nowhere.wav".to_owned()]);
    let began = Instant::now();

    let measured = loop {
        let (recordings, are_all_read) =
            stage.follows_the_recordings(&files).expect("it is edited");

        if are_all_read || began.elapsed() > Duration::from_secs(20) {
            break recordings.clone();
        }

        thread::sleep(Duration::from_millis(5));
    };
    let voice = &measured["voice.wav"];

    assert_eq!(measured.len(), 1);
    assert!((voice.lasts - 2.0).abs() < 1e-6);
    assert!(voice.envelope.is_some());

    let view = stage.view(None).expect("a view");
    let mut said_at = |seconds: Option<f64>| {
        stage.stands_at_a_moment(seconds.map(|seconds| Moment {
            cutscene: id("tells"),
            seconds,
            goes: false,
            is_looked_through: true,
        }));
        stage.advance(A_FRAME);
        stage.wait_for_what_is_coming();
        stage
            .lays_its_whole_interface(
                Area::whole(Size {
                    width: 800,
                    height: 600,
                }),
                &view,
            )
            .expect("it is laid out");

        stage
            .subtitles_shown()
            .into_iter()
            .map(|(says, _)| says)
            .collect::<Vec<String>>()
    };

    assert!(said_at(None).is_empty());
    assert!(said_at(Some(3.0)).is_empty());
    assert_eq!(said_at(Some(4.2)), ["Come"]);
    assert_eq!(said_at(Some(4.6)), ["nearer"]);
    assert!(said_at(Some(5.5)).is_empty());
    assert!(said_at(None).is_empty());
}
