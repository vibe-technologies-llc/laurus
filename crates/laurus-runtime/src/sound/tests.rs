use std::{
    collections::HashSet,
    path::Path,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use glam::{DVec3, Vec3};
use laurus_audio::{Clip, Desk, Ears, Mixer, Piece, desk_and_mixer};
use laurus_physics::Solid;
use laurus_scene::{Clock, Id, Known, Place, Scene, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{GoesWhenHeard, Held, Sound, Sounds};
use crate::{game::Game, preferences::Volumes, roots::Roots, watch::Watcher};

const A_TWENTIETH: Duration = Duration::from_millis(50);
const FRAMES_OF_A_TWENTIETH: usize = 2400;
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const SILENT: f32 = 1e-3;
const SECONDS_OF_THE_BELL: f32 = 0.5;

struct Room {
    game: Game,
    sounds: Sounds,
    desk: Desk,
    mixer: Mixer,
}

fn bell() -> Arc<Clip> {
    let rate = 8000;
    let frames = (rate as f32 * SECONDS_OF_THE_BELL) as usize;
    let samples = (0..frames)
        .map(|frame| 0.5 * (frame as f32 * 0.7).sin())
        .collect();

    Arc::new(Clip::of(rate, 1, samples).expect("a clip"))
}

fn ringing() -> Sound {
    Sound {
        file: "bell.wav".to_owned(),
        ..Sound::default()
    }
}

fn at(at: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at,
        ..Place::default()
    })
}

impl Room {
    fn with(entities: impl IntoIterator<Item = (&'static str, Written)>) -> Self {
        let mut game = Game::default();
        let roots = Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""));
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots, &watcher);

        let (desk, mixer) = desk_and_mixer();

        sounds
            .pieces
            .insert("bell.wav".to_owned(), Held::Here(Piece::Clip(bell())));
        game.begin(&Scene {
            entities: entities
                .into_iter()
                .map(|(name, written)| (Id::new(name).expect("an id"), written))
                .collect(),
            ..Scene::default()
        })
        .expect("a scene");

        Self {
            game,
            sounds,
            desk,
            mixer,
        }
    }

    fn passes(&mut self, with_a_desk: bool) -> f32 {
        self.heard_at(with_a_desk, 1.0)
    }

    fn heard_at(&mut self, with_a_desk: bool, volume: f32) -> f32 {
        let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

        self.game.advance(A_TWENTIETH);
        self.sounds.hear(
            &mut self.game.world,
            with_a_desk.then_some(&mut self.desk),
            EARS,
            A_TWENTIETH,
            volume,
        );
        self.mixer.fill(&mut samples);

        let last = &samples[samples.len() / 2..];

        (last.iter().map(|sample| sample * sample).sum::<f32>() / last.len() as f32).sqrt()
    }

    fn sound(&mut self, of: &str) -> &mut Sound {
        let id = Id::new(of).expect("an id");
        let entity = self
            .game
            .world
            .resource::<Known>()
            .entity(&id)
            .expect("an entity");

        self.game
            .world
            .get_mut::<Sound>(entity)
            .expect("a sound")
            .into_inner()
    }
}

#[test]
fn a_sound_is_over_when_it_has_been_heard_and_is_heard_again_when_asked_for() {
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&ringing()))]);

    assert!(room.passes(true) > 0.01);

    for _ in 0..20 {
        room.passes(true);
    }

    assert!(!room.sound("bell").plays);
    assert!(room.passes(true) < SILENT);

    room.sound("bell").plays = true;

    assert!(room.passes(true) > 0.01);

    room.sound("bell").plays = false;
    room.passes(true);

    assert!(room.passes(true) < SILENT);
}

#[test]
fn a_sound_ends_though_nothing_can_be_heard() {
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&ringing()))]);

    for _ in 0..20 {
        room.passes(false);
    }

    assert!(!room.sound("bell").plays);
}

#[test]
fn a_sound_that_loops_goes_on_and_is_still_while_the_world_is() {
    let mut room = Room::with([(
        "bell",
        at([0.0, 0.0, -1.0]).with(&Sound {
            loops: true,
            ..ringing()
        }),
    )]);

    for _ in 0..40 {
        assert!(room.passes(true) > 0.01);
    }

    room.game.world.resource_mut::<Clock>().is_paused = true;
    room.passes(true);

    assert!(room.passes(true) < SILENT);

    room.game.world.resource_mut::<Clock>().is_paused = false;

    assert!(room.passes(true) > 0.01);
}

#[test]
fn a_wall_in_between_muffles_a_sound_and_what_makes_it_does_not() {
    let in_a_shell = || {
        at([0.0, 0.0, -10.0])
            .with(&Sound {
                loops: true,
                ..ringing()
            })
            .with(&Solid::default())
    };
    let wall = at([0.0, 0.0, -5.0]).with(&Solid {
        size: [10.0, 10.0, 0.5],
        ..Solid::default()
    });
    let strength = |mut room: Room| {
        for _ in 0..10 {
            room.passes(true);
        }

        room.passes(true)
    };

    let open = strength(Room::with([("bell", in_a_shell())]));
    let walled = strength(Room::with([("bell", in_a_shell()), ("wall", wall)]));

    assert!(open > 0.005, "{open}");
    assert!(walled < open / 3.0, "{walled} of {open}");
}

#[test]
fn a_sound_that_is_missing_is_over_and_the_rest_are_heard() {
    let missing = Sound {
        file: "nowhere.wav".to_owned(),
        ..Sound::default()
    };

    let mut room = Room::with([
        ("missing", at([0.0, 0.0, -1.0]).with(&missing)),
        (
            "outside",
            at([0.0, 0.0, -1.0]).with(&Sound {
                file: "../scene.wav".to_owned(),
                ..Sound::default()
            }),
        ),
        (
            "bell",
            at([0.0, 0.0, -1.0]).with(&Sound {
                loops: true,
                ..ringing()
            }),
        ),
    ]);

    room.sounds
        .bring(&HashSet::from(["nowhere.wav".to_owned()]));

    assert!(room.passes(true) > 0.01);
    assert!(!room.sound("missing").plays);

    let began = Instant::now();

    while room.sound("outside").plays && began.elapsed() < Duration::from_secs(10) {
        sleep(Duration::from_millis(5));
        room.passes(true);
    }

    assert!(!room.sound("outside").plays);
}

#[test]
fn a_sound_a_script_plays_is_gone_when_it_has_been_heard() {
    let mut room = Room::with([]);

    let world = &mut room.game.world;

    world
        .resource_mut::<Scripts>()
        .read(
            "rings.rhai",
            r#"fn begins() { play("bell.wav", vec(0, 0, -2), 6); }"#,
        )
        .expect("a script");
    world.spawn(Script {
        file: "rings.rhai".to_owned(),
        ..Script::default()
    });

    assert!(room.passes(true) > 0.01);

    let mut passing = room.game.world.query::<&GoesWhenHeard>();

    assert_eq!(passing.iter(&room.game.world).count(), 1);

    for _ in 0..20 {
        room.passes(true);
    }

    let faults = &room.game.world.resource::<Faults>().0;

    assert_eq!(passing.iter(&room.game.world).count(), 0);
    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn a_scene_that_is_left_is_silent() {
    let mut room = Room::with([(
        "bell",
        at([0.0, 0.0, -1.0]).with(&Sound {
            loops: true,
            ..ringing()
        }),
    )]);
    let mut samples = vec![1.0; FRAMES_OF_A_TWENTIETH * 2];

    assert!(room.passes(true) > 0.01);

    room.sounds.fall_silent(Some(&mut room.desk));

    for _ in 0..3 {
        room.mixer.fill(&mut samples);
    }

    assert!(samples.iter().all(|sample| sample.abs() < SILENT));
}

#[test]
fn a_group_turned_down_is_quieter_and_a_silent_one_still_comes_to_its_end() {
    let loops = Sound {
        loops: true,
        group: "music".to_owned(),
        ..ringing()
    };
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&loops))]);

    let turned = |room: &mut Room, group: &str, to: f32| {
        assert!(room.game.world.resource_mut::<Volumes>().set(group, to));

        room.passes(true);
        room.passes(true)
    };

    let whole = turned(&mut room, "music", 1.0);
    let half = turned(&mut room, "music", 0.5);

    assert!((half / whole - 0.25).abs() < 0.02, "{half} of {whole}");
    assert!((turned(&mut room, "voices", 0.0) / half - 1.0).abs() < 0.05);
    assert!(turned(&mut room, "whole", 0.0) < SILENT);

    room.sound("bell").loops = false;

    for _ in 0..20 {
        room.passes(true);
    }

    assert!(!room.sound("bell").plays);
}

#[test]
fn a_sound_written_again_goes_on_from_where_it_was_and_a_broken_one_as_it_was() {
    let rings = Sound {
        loops: true,
        ..ringing()
    };
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&rings))]);

    let silent = Clip::of(8000, 1, vec![0.0; 8000]).expect("a clip");
    let is_read = |room: &Room, piece| {
        room.sounds
            .says
            .send(("bell.wav".to_owned(), piece))
            .expect("it is heard of");
    };

    assert!(room.passes(true) > 0.01);

    is_read(&room, None);
    room.passes(true);

    assert!(room.passes(true) > 0.01);

    is_read(&room, Some(Piece::Clip(Arc::new(silent))));
    room.passes(true);

    assert!(room.passes(true) < SILENT);
    assert!(room.sound("bell").plays);

    is_read(&room, Some(Piece::Clip(bell())));
    room.passes(true);

    assert!(room.passes(true) > 0.01);
}

#[test]
fn muting_the_preview_leaves_the_games_own_volumes_alone() {
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&ringing()))]);

    assert!(room.heard_at(true, 0.0) < SILENT);
    assert_eq!(*room.game.world.resource::<Volumes>(), Volumes::default());
    assert!(room.passes(true) > 0.01);
}
