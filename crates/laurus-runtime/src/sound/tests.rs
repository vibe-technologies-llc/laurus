mod along;
mod faced;
mod grouped;
mod led;
mod reach;
mod told;
mod treated;
mod under_water;
mod varied;
mod voiced;
mod ways;

use std::{
    collections::HashSet,
    f32::consts::TAU,
    path::Path,
    slice,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With, world::Mut};
use glam::{Affine3A, DVec3, Vec3};
use laurus_asset::{Between, Joint, Keys, Rig, Track, rows_of};
use laurus_audio::{
    Bands, Bent, Clip, Desk, Ears, MOST_VOICES, Mixer, Piece, RATE, Sounding, desk_and_mixer,
};
use laurus_physics::{
    Barrier, Driving, Forms, Leaf, Solid, Sounds as Stuff, Traced, Vehicle, Walker,
};
use laurus_scene::{Clock, Id, Known, Model, Place, Resting, Scene, Weather, Whole, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{
    GoesWhenHeard, Held, MOST_ECHOING, OnASheet, SentTo, Sound, Sounds, WasRead,
    engine::{Engine, Revs},
    storm::{Storm, THUNDER},
};
use crate::{
    game::Game,
    motion::{Motion, Rigs},
    preferences::Volumes,
    roots::Roots,
    voices,
    watch::Watcher,
};

const A_TWENTIETH: Duration = Duration::from_millis(50);
const A_SIXTIETH_OF_A_SECOND: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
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
        Self::of(&Scene {
            entities: entities
                .into_iter()
                .map(|(name, written)| (Id::new(name).expect("an id"), written))
                .collect(),
            ..Scene::default()
        })
    }

    fn of(scene: &Scene) -> Self {
        let mut game = Game::default();
        let roots = Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""));
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots, &watcher);

        let (desk, mixer) = desk_and_mixer();

        sounds
            .pieces
            .insert("bell.wav".to_owned(), Held::Here(Piece::Clip(bell())));
        game.begin(scene).expect("a scene");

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
            (&EARS, volume),
            &[],
            A_TWENTIETH,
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
fn a_sound_sent_to_a_moment_goes_on_from_there_and_is_over_the_sooner() {
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&ringing()))]);

    let bell = room
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("bell").expect("an id"))
        .expect("a bell");

    room.passes(true);
    room.game
        .world
        .entity_mut(bell)
        .insert(SentTo(f64::from(SECONDS_OF_THE_BELL) - 0.12));

    assert!(room.passes(true) > 0.01);
    assert!(room.game.world.get::<SentTo>(bell).is_none());
    assert!(room.sound("bell").plays);

    room.passes(true);
    room.passes(true);

    assert!(!room.sound("bell").plays);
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
fn a_world_that_is_stopped_for_a_moment_is_silent_but_for_what_is_heard_everywhere() {
    let heard_while_stopped = |everywhere: bool| {
        let mut room = Room::with([(
            "bell",
            at([0.0, 0.0, -1.0]).with(&Sound {
                loops: true,
                everywhere,
                ..ringing()
            }),
        )]);

        room.passes(true);
        room.game
            .world
            .resource_mut::<Scripts>()
            .read("stops.rhai", "fn begins() { slow_down(0.0, 0.5, 0.0); }")
            .expect("a script");
        room.game.world.spawn(Script {
            file: "stops.rhai".to_owned(),
            ..Script::default()
        });

        for _ in 0..3 {
            room.passes(true);
        }

        let stopped = room.passes(true);

        for _ in 0..12 {
            room.passes(true);
        }

        (stopped, room.passes(true))
    };

    let (bell, bell_after) = heard_while_stopped(false);
    let (music, music_after) = heard_while_stopped(true);

    assert!(bell < SILENT, "{bell}");
    assert!(bell_after > 0.01, "{bell_after}");
    assert!(music > 0.01, "{music}");
    assert!(music_after > 0.01, "{music_after}");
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
    let is_read = |room: &Room, piece: Option<Piece>| {
        room.sounds
            .says
            .send(WasRead {
                file: "bell.wav".to_owned(),
                heard: piece.map(|piece| voices::Heard {
                    piece,
                    begins_after: 0.0,
                    spoken: None,
                }),
            })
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

fn a_car_that_hums() -> Room {
    let motor = Sound {
        file: String::new(),
        loops: true,
        ..Sound::default()
    };

    Room::with([(
        "car",
        at([0.0, 0.0, -1.0])
            .with(&Vehicle::default())
            .with(&motor)
            .with(&Engine::default()),
    )])
}

fn turns(room: &mut Room, rpm: f32, throttle: f32) {
    let id = Id::new("car").expect("an id");
    let car = room
        .game
        .world
        .resource::<Known>()
        .entity(&id)
        .expect("an entity");

    let mut driving = Driving::resumed(1, rpm, 0.0);

    driving.throttle = throttle;
    room.game.world.entity_mut(car).insert(driving);
}

fn heard_of_the_engine(room: &Room) -> Revs {
    room.sounds
        .playing
        .values()
        .find_map(|playing| playing.revs)
        .expect("an engine is heard")
}

fn filled(room: &mut Room, frames: usize) -> Vec<f32> {
    let mut all = Vec::new();

    for _ in 0..frames {
        let mut samples = vec![0.0; 800 * 2];

        room.game.advance(A_SIXTIETH_OF_A_SECOND);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&EARS, 1.0),
            &[],
            A_SIXTIETH_OF_A_SECOND,
        );
        room.mixer.fill(&mut samples);
        all.extend(samples.iter().step_by(2));
    }

    all
}

fn steepest(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|two| (two[1] - two[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn an_engine_is_heard_at_the_pitch_of_its_rpm_and_louder_with_its_throttle() {
    let engine = Engine::default();
    let vehicle = Vehicle::default();
    let middle = (vehicle.idle + vehicle.redline) / 2.0;

    let mut room = a_car_that_hums();

    for (rpm, throttle, pitch, quieter_by) in [
        (vehicle.idle, 0.0, engine.at_idle, engine.let_off),
        (
            middle,
            0.5,
            (engine.at_idle + engine.at_most) / 2.0,
            engine.let_off / 2.0,
        ),
        (vehicle.redline, 1.0, engine.at_most, 0.0),
        (vehicle.redline * 2.0, 1.0, engine.at_most, 0.0),
    ] {
        turns(&mut room, rpm, throttle);
        filled(&mut room, 90);

        let heard = heard_of_the_engine(&room);

        assert!((heard.pitch - pitch).abs() < 1e-3, "{rpm}: {heard:?}");
        assert!(
            (heard.quieter_by - quieter_by).abs() < 1e-2,
            "{rpm}: {heard:?}"
        );
    }
}

#[test]
fn an_engine_that_jumps_in_rpm_glides_to_its_pitch_without_a_click() {
    let engine = Engine::default();
    let vehicle = Vehicle::default();

    let mut room = a_car_that_hums();

    turns(&mut room, vehicle.redline, 1.0);
    filled(&mut room, 30);

    let at_most = steepest(&filled(&mut room, 30));

    turns(&mut room, vehicle.idle, 0.0);
    filled(&mut room, 90);

    let jumps_from = filled(&mut room, 10);

    turns(&mut room, vehicle.redline, 1.0);

    let first = filled(&mut room, 1);
    let glided = heard_of_the_engine(&room).pitch;
    let jumped = [jumps_from, first, filled(&mut room, 40)].concat();

    assert!(
        glided > engine.at_idle + 0.1 && glided < engine.at_most - 0.5,
        "{glided}"
    );
    assert!(at_most > 0.0);
    assert!(
        steepest(&jumped) < at_most * 1.25,
        "{} against {at_most}",
        steepest(&jumped)
    );
}

#[test]
fn an_engine_comes_back_from_a_save_at_the_pitch_its_rpm_was() {
    let engine = Engine::default();
    let mut room = a_car_that_hums();

    turns(&mut room, Vehicle::default().redline, 1.0);
    filled(&mut room, 1);

    assert_eq!(heard_of_the_engine(&room).pitch, engine.at_most);
}

const FACES_OF_A_BOX: [[u32; 4]; 6] = [
    [0, 1, 3, 2],
    [4, 6, 7, 5],
    [0, 4, 5, 1],
    [2, 3, 7, 6],
    [0, 2, 6, 4],
    [1, 5, 7, 3],
];
const DOOR: &str = "door.glb";
const SECONDS_TO_OPEN_IT: f64 = 1.0;
const OPENED_BY: f64 = 90.0;

fn a_box(size: [f32; 3], middle: [f32; 3]) -> Barrier {
    Barrier::of(traced(Stuff::Stone, size, middle), Vec::new()).expect("a barrier")
}

fn traced(sounds: Stuff, size: [f32; 3], middle: [f32; 3]) -> Traced {
    let corners: Vec<Vec3> = (0..8)
        .map(|corner| {
            let side = |axis: usize| f32::from(corner >> axis & 1 == 1) - 0.5;

            Vec3::from(middle) + Vec3::new(side(0), side(1), side(2)) * Vec3::from(size)
        })
        .collect();
    let triangles = FACES_OF_A_BOX
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .collect();

    Traced::all_of(sounds, corners, triangles)
}

fn a_sheet(wide: f32) -> Barrier {
    let half = wide / 2.0;
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]]
        .map(|[x, y]| Vec3::new(x, y, 0.0));
    let triangles = vec![[0, 1, 2], [0, 2, 3]];

    let traced = Traced::all_of(Stuff::Stone, corners.to_vec(), triangles);

    Barrier::of(traced, Vec::new()).expect("a sheet")
}

fn model(file: &str) -> Model {
    Model {
        file: file.to_owned(),
        ..Model::default()
    }
}

fn gets_by(passes: &Bands, bent: Option<&Bent>) -> f32 {
    let round = bent.map_or(0.0, |bent| bent.kept.loudness());

    passes.loudness().hypot(round)
}

impl Room {
    fn brings(&mut self, file: &str, barrier: Barrier) {
        self.game
            .world
            .resource_mut::<Forms>()
            .keep_barrier(file.to_owned(), Some(barrier));
    }

    fn entity(&self, of: &str) -> Entity {
        self.game
            .world
            .resource::<Known>()
            .entity(&Id::new(of).expect("an id"))
            .expect("an entity")
    }

    fn passes_for(&mut self, seconds: f64) {
        for _ in 0..(seconds / A_TWENTIETH.as_secs_f64()).ceil() as usize {
            self.passes(true);
        }
    }

    fn let_through(&self, of: &str) -> f32 {
        let arriving = &self.sounds.playing[&self.entity(of)].arriving;

        gets_by(&arriving.passes, arriving.bent.as_ref())
    }

    fn echoes(&self, of: &str) -> Vec<DVec3> {
        self.sounds.playing[&self.entity(of)]
            .arriving
            .mirrored
            .iter()
            .flatten()
            .map(|mirrored| mirrored.at)
            .collect()
    }

    fn place(&mut self, of: &str) -> Mut<'_, Place> {
        let entity = self.entity(of);

        self.game.world.get_mut(entity).expect("a place")
    }
}

fn ringing_on() -> Sound {
    Sound {
        loops: true,
        ..ringing()
    }
}

#[test]
fn a_model_without_a_solid_stops_a_sound_and_echoes_it_wherever_it_is_moved_to() {
    let mut room = Room::with([
        ("bell", at([0.0, 0.0, -8.0]).with(&ringing_on())),
        ("wall", at([0.0, 0.0, -4.0]).with(&model("wall.glb"))),
    ]);

    room.passes_for(1.0);

    let before_it_is_brought = room.let_through("bell");

    room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));
    room.passes_for(2.0);

    let behind_it = room.let_through("bell");

    room.place("wall").at = [0.0, 0.0, -20.0];
    room.passes_for(2.0);

    let before_it = room.let_through("bell");
    let echoes = room.echoes("bell");

    room.game.world.resource_mut::<Forms>().let_go("wall.glb");
    room.passes_for(2.0);

    assert_eq!(before_it_is_brought, 1.0);
    assert!(behind_it < 0.1, "{behind_it}");
    assert!(before_it > 0.99, "{before_it}");
    assert_eq!(echoes.len(), 1);
    assert!(echoes[0].distance(DVec3::NEG_Z * 31.6) < 1e-3, "{echoes:?}");
    assert!(room.echoes("bell").is_empty());
}

#[test]
fn a_wall_of_a_single_sheet_stops_a_sound_as_a_thick_one_does() {
    let through = |wall: f64| {
        let mut room = Room::with([
            ("bell", at([0.0, 0.0, -8.0]).with(&ringing_on())),
            ("wall", at([0.0, 0.0, wall]).with(&model("wall.glb"))),
        ]);

        room.brings("wall.glb", a_sheet(40.0));
        room.passes_for(1.0);
        room.let_through("bell")
    };
    let heard = [-1.0, -2.0, -3.3, -4.1, -5.7, -7.0].map(through);

    assert!(heard.iter().all(|heard| *heard < 0.05), "{heard:?}");
}

#[test]
fn a_model_with_a_solid_is_heard_as_its_solid_says_and_one_worn_by_a_walker_is_no_wall() {
    let through = |wears: &dyn Fn(Written) -> Written| {
        let wall = at([0.0, 0.0, -4.0]).with(&model("wall.glb"));
        let mut room = Room::with([
            ("bell", at([0.0, 0.0, -8.0]).with(&ringing_on())),
            ("wall", wears(wall)),
        ]);

        room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));
        room.passes_for(1.0);
        room.let_through("bell")
    };
    let solid = |sounds_like: &str| Solid {
        size: [20.0, 20.0, 0.4],
        sounds_like: sounds_like.to_owned(),
        ..Solid::default()
    };

    let by_the_model = through(&|wall| wall);
    let by_cloth = through(&|wall| wall.with(&solid("cloth")));
    let by_one_who_walks = through(&|wall| wall.with(&Walker::default()));

    assert!(by_cloth > 3.0 * by_the_model, "{by_cloth} {by_the_model}");
    assert!(by_cloth < 0.9, "{by_cloth}");
    assert!(by_one_who_walks > 0.8, "{by_one_who_walks}");
}

#[test]
fn a_wall_drawn_by_one_entity_and_solid_by_another_is_one_wall() {
    let through = |with_the_model: bool| {
        let solid = Solid {
            size: [20.0, 20.0, 0.3],
            ..Solid::default()
        };
        let mut room = Room::with([
            ("bell", at([0.0, 0.0, -8.0]).with(&ringing_on())),
            ("wall", at([0.0, 0.0, -4.0]).with(&model("wall.glb"))),
            ("felt", at([0.0, 0.0, -4.0]).with(&solid)),
        ]);

        if with_the_model {
            room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));
        }

        room.passes_for(1.0);
        room.sounds.playing[&room.entity("bell")].arriving.passes
    };

    assert_eq!(through(true), through(false));
}

#[test]
fn a_sound_in_the_model_that_makes_it_is_not_muffled_by_it() {
    let through = |size: f32| {
        let mut room = Room::with([
            ("set", at([0.0, 0.0, -8.0]).with(&model("set.glb"))),
            (
                "bell",
                Written {
                    parent: Some(Id::new("set").expect("an id")),
                    ..at([0.0; 3]).with(&ringing_on())
                },
            ),
        ]);

        room.brings("set.glb", a_box([size; 3], [0.0; 3]));
        room.passes_for(1.0);
        room.let_through("bell")
    };

    assert_eq!(through(2.0), 1.0);
    assert!(through(8.0) < 0.2);
}

fn heard_as_a_door_opens(frames_a_second: u32) -> Vec<f32> {
    let mut room = Room::with([
        ("bell", at([0.3, 0.0, -4.0]).with(&ringing_on())),
        ("left", at([-5.5, 0.0, 0.0]).with(&model("wall.glb"))),
        ("right", at([5.5, 0.0, 0.0]).with(&model("wall.glb"))),
        ("door", at([-0.5, 0.0, 0.0]).with(&model(DOOR))),
    ]);
    let ears = Ears {
        at: DVec3::new(0.1, 0.0, 4.0),
        ..EARS
    };
    let a_frame = Duration::from_secs(1) / frames_a_second;

    room.brings("wall.glb", a_box([10.0, 40.0, 0.3], [0.0; 3]));
    room.brings(DOOR, a_box([1.0, 40.0, 0.05], [0.5, 0.0, 0.0]));

    let mut heard = Vec::new();

    for frame in 0..frames_a_second * 2 {
        let gone = f64::from(frame + 1) / f64::from(frames_a_second);

        room.place("door").bearing = (OPENED_BY * (gone / SECONDS_TO_OPEN_IT).min(1.0)) as f32;
        room.game.advance(a_frame);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&ears, 1.0),
            &[],
            a_frame,
        );
        room.mixer
            .fill(&mut vec![0.0; 2 * 48_000 / frames_a_second as usize]);

        if (frame + 1) % (frames_a_second / 6) == 0 {
            heard.push(20.0 * room.let_through("bell").log10());
        }
    }

    heard
}

#[test]
fn a_door_that_is_opened_lets_a_sound_in_alike_at_any_frame_rate() {
    let [slow, fast] = [30, 144].map(heard_as_a_door_opens);

    let all_the_louder = slow.windows(2).all(|step| step[1] > step[0] - 0.5);
    let apart = slow
        .iter()
        .zip(&fast)
        .map(|(slow, fast)| (slow - fast).abs())
        .fold(0.0, f32::max);

    assert!(slow[0] < -20.0, "{slow:?}");
    assert!(slow[slow.len() - 1] > -4.0, "{slow:?}");
    assert!(all_the_louder, "{slow:?}");
    assert!(apart < 1.5, "{slow:?} {fast:?}");
}

const GATE: &str = "gate.glb";
const LEAF: u32 = 1;
const METRES_A_LEAF_SLIDES: f32 = 6.0;
const SECONDS_SHUT: u32 = 1;
const SECONDS_IT_TAKES: u32 = 3;
const TOLD_A_SECOND: u32 = 6;
const TONE: &str = "tone.wav";

fn sliding() -> Rig {
    let joint = |name: &str, under| Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::IDENTITY),
    };

    Rig {
        joints: vec![joint("frame", None), joint("leaf", Some(0))],
        clips: vec![laurus_asset::Clip {
            name: "opens".to_owned(),
            seconds: 1.0,
            tracks: vec![Track {
                joint: LEAF,
                between: Between::Straight,
                seconds: vec![0.0, 1.0],
                keys: Keys::Places(vec![[0.0; 3], [METRES_A_LEAF_SLIDES, 0.0, 0.0]]),
            }],
            weighings: Vec::new(),
            turnings: Vec::new(),
            swappings: Vec::new(),
        }],
        ..Rig::default()
    }
}

fn a_tone_that_closes_on_itself() -> Arc<Clip> {
    let samples = (0..RATE / 2)
        .map(|frame| 0.5 * (TAU * 440.0 * frame as f32 / RATE as f32).sin())
        .collect();

    Arc::new(Clip::of(RATE, 1, samples).expect("a clip"))
}

struct Opened {
    let_through: Vec<f32>,
    samples: Vec<f32>,
}

fn heard_as_a_gate_opens(frames_a_second: u32) -> Opened {
    let tone = Sound {
        file: TONE.to_owned(),
        ..ringing_on()
    };
    let shut = Motion {
        clip: "opens".to_owned(),
        plays: false,
        loops: false,
        ..Motion::default()
    };

    let mut room = Room::with([
        ("bell", at([0.0, 0.0, -4.0]).with(&tone)),
        ("left", at([-7.0, 0.0, 0.0]).with(&model("wall.glb"))),
        ("right", at([7.0, 0.0, 0.0]).with(&model("wall.glb"))),
        ("gate", at([0.0; 3]).with(&model(GATE)).with(&shut)),
    ]);
    let ears = Ears {
        at: DVec3::Z * 4.0,
        ..EARS
    };
    let a_frame = Duration::from_secs(1) / frames_a_second;
    let samples_a_frame = 2 * RATE as usize / frames_a_second as usize;

    let leaf = Leaf {
        joint: LEAF,
        at_rest: Affine3A::IDENTITY,
        traced: traced(Stuff::Stone, [4.0, 40.0, 0.2], [0.0; 3]),
    };

    room.sounds.pieces.insert(
        TONE.to_owned(),
        Held::Here(Piece::Clip(a_tone_that_closes_on_itself())),
    );
    room.game
        .world
        .resource_mut::<Rigs>()
        .keep(GATE, &mut Arc::new(sliding()));
    room.brings("wall.glb", a_box([10.0, 40.0, 0.3], [0.0; 3]));
    room.brings(
        GATE,
        Barrier::of(Traced::default(), vec![leaf]).expect("a gate"),
    );

    let gate = room.entity("gate");
    let mut opened = Opened {
        let_through: Vec::new(),
        samples: Vec::new(),
    };

    for frame in 0..frames_a_second * SECONDS_IT_TAKES {
        let mut samples = vec![0.0; samples_a_frame];

        if frame == frames_a_second * SECONDS_SHUT {
            room.game
                .world
                .get_mut::<Motion>(gate)
                .expect("a motion")
                .plays = true;
        }

        room.game.advance(a_frame);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&ears, 1.0),
            &[],
            a_frame,
        );
        room.mixer.fill(&mut samples);
        opened.samples.extend(samples.iter().step_by(2));

        if (frame + 1).is_multiple_of(frames_a_second / TOLD_A_SECOND) {
            opened
                .let_through
                .push(20.0 * room.let_through("bell").log10());
        }
    }

    opened
}

#[test]
fn a_gate_a_clip_opens_stops_a_sound_while_it_is_shut_and_lets_it_in_alike_at_any_frame_rate() {
    let [slow, fast] = [30, 144].map(|rate| heard_as_a_gate_opens(rate).let_through);

    let shut = (SECONDS_SHUT * TOLD_A_SECOND) as usize;
    let all_the_louder = slow.windows(2).all(|step| step[1] > step[0] - 0.5);
    let apart = slow
        .iter()
        .zip(&fast)
        .map(|(slow, fast)| (slow - fast).abs())
        .fold(0.0, f32::max);

    assert!(slow[..shut].iter().all(|heard| *heard < -15.0), "{slow:?}");
    assert!(slow[slow.len() - 1] > -1.0, "{slow:?}");
    assert!(all_the_louder, "{slow:?}");
    assert!(apart < 1.5, "{slow:?} {fast:?}");
}

#[test]
fn nothing_clicks_as_a_gate_opens() {
    let Opened { samples, .. } = heard_as_a_gate_opens(60);

    let a_second = RATE as usize;
    let begun = &samples[a_second / 4..];
    let at_most = steepest(&samples[samples.len() - a_second / 2..]);

    assert!(at_most > 0.0);
    assert!(
        steepest(begun) < at_most * 1.05,
        "{} against {at_most}",
        steepest(begun)
    );
}

#[test]
fn what_hangs_from_a_figure_that_moves_is_no_wall_and_what_hangs_from_a_gate_is_one() {
    let through = |bears: Option<Barrier>| {
        let worn = Written {
            parent: Some(Id::new("bearer").expect("an id")),
            ..at([0.0; 3]).with(&model("wall.glb"))
        };
        let mut room = Room::with([
            ("bell", at([0.0, 0.0, -8.0]).with(&ringing_on())),
            (
                "bearer",
                at([0.0, 0.0, -4.0])
                    .with(&model("bearer.glb"))
                    .with(&Motion::default()),
            ),
            ("worn", worn),
        ]);

        if let Some(barrier) = bears {
            room.brings("bearer.glb", barrier);
        }

        room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));
        room.passes_for(1.0);
        room.let_through("bell")
    };

    assert!(through(None) > 0.9);
    assert!(through(Some(a_box([1.0; 3], [0.0, 30.0, 0.0]))) < 0.1);
}

#[test]
fn a_model_lets_by_as_much_as_what_it_is_made_of_and_a_solid_has_the_last_word() {
    let through = |stuff: Stuff, solid: Option<&str>| {
        let wall = at([0.0, 0.0, -4.0]).with(&model("wall.glb"));
        let wall = match solid {
            None => wall,
            Some(sounds_like) => wall.with(&Solid {
                size: [200.0, 200.0, 0.4],
                sounds_like: sounds_like.to_owned(),
                ..Solid::default()
            }),
        };
        let mut room = Room::with([
            ("bell", at([0.0, 0.0, -8.0]).with(&ringing_on())),
            ("wall", wall),
        ]);
        let traced = traced(stuff, [200.0, 200.0, 0.4], [0.0; 3]);

        room.brings(
            "wall.glb",
            Barrier::of(traced, Vec::new()).expect("a barrier"),
        );
        room.passes_for(1.0);
        room.let_through("bell")
    };

    let [stone, metal, wood, cloth] =
        [Stuff::Stone, Stuff::Metal, Stuff::Wood, Stuff::Cloth].map(|stuff| through(stuff, None));

    assert!(stone < metal && metal < wood && wood < cloth);
    assert_eq!(through(Stuff::Cloth, Some("stone")), stone);
}

fn film_at(room: &Room, z: f64) -> OnASheet {
    OnASheet {
        of: room.entity("sheet"),
        sound: Sound {
            file: "film.webm".to_owned(),
            loops: true,
            ..Sound::default()
        },
        at: DVec3::Z * z,
    }
}

fn from_a_sheet(room: &mut Room, z: f64, (passed, frames): (Duration, u32)) -> Vec<Sounding> {
    let film = film_at(room, z);

    (0..frames)
        .map(|_| {
            room.game.advance(passed);

            let from_sheets = room.sounds.hear(
                &mut room.game.world,
                None,
                (&EARS, 1.0),
                slice::from_ref(&film),
                passed,
            );

            assert_eq!(from_sheets.len(), 1);
            assert_eq!(from_sheets[0].0, film.of);

            from_sheets[0].1
        })
        .collect()
}

#[test]
fn a_film_on_a_sheet_meets_walls_is_echoed_and_rings_in_a_room_as_a_sound_there_does() {
    let mut room = Room::with([
        ("sheet", at([0.0, 0.0, -8.0])),
        ("wall", at([0.0, 0.0, -4.0]).with(&model("wall.glb"))),
    ]);
    let a_second = (A_TWENTIETH, 20);
    let last = |heard: Vec<Sounding>| *heard.last().expect("a sounding");
    let gets_by = |heard: &Sounding| gets_by(&heard.passes, heard.bent.as_ref());

    let open = last(from_a_sheet(&mut room, -8.0, a_second));

    room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));

    let behind = last(from_a_sheet(&mut room, -8.0, a_second));

    room.place("wall").at = [0.0, 0.0, -20.0];

    let before = last(from_a_sheet(&mut room, -8.0, a_second));

    room.brings("wall.glb", a_box([30.0; 3], [0.0, 0.0, 20.0]));

    let within = last(from_a_sheet(&mut room, -8.0, a_second));

    assert_eq!(gets_by(&open), 1.0);
    assert_eq!((open.sent, open.mirrored), (0.0, [None; 6]));
    assert!(gets_by(&behind) < 0.1, "{behind:?}");
    assert!(gets_by(&before) > 0.95, "{before:?}");
    assert_eq!(before.mirrored.iter().flatten().count(), 1);
    assert!(within.sent > open.sent, "{within:?}");
}

#[test]
fn a_wall_that_comes_before_a_film_shuts_it_out_alike_at_any_frame_rate() {
    let half_a_second = |rate: u32| {
        let mut room = Room::with([
            ("sheet", at([0.0, 0.0, -8.0])),
            ("wall", at([0.0, 0.0, -20.0]).with(&model("wall.glb"))),
        ]);
        let a_frame = Duration::from_secs(1) / rate;

        room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));
        from_a_sheet(&mut room, -8.0, (a_frame, rate));
        room.place("wall").at = [0.0, 0.0, -4.0];

        from_a_sheet(&mut room, -8.0, (a_frame, rate / 2))
            .iter()
            .skip(rate as usize / 10 - 1)
            .step_by(rate as usize / 10)
            .map(|heard| 20.0 * gets_by(&heard.passes, heard.bent.as_ref()).log10())
            .collect::<Vec<f32>>()
    };
    let [slow, fast] = [30, 150].map(half_a_second);

    let apart = slow
        .iter()
        .zip(&fast)
        .map(|(slow, fast)| (slow - fast).abs())
        .fold(0.0, f32::max);

    assert_eq!((slow.len(), fast.len()), (5, 5));
    assert!(slow.windows(2).all(|step| step[1] < step[0]), "{slow:?}");
    assert!(apart < 1.5, "{slow:?} {fast:?}");
}

#[test]
fn only_the_loudest_of_many_sounds_are_echoed() {
    let named: Vec<String> = (0..2 * MOST_ECHOING)
        .map(|bell| format!("bell-{bell}"))
        .collect();
    let mut room = Room::with(
        named
            .iter()
            .enumerate()
            .map(|(bell, name)| {
                let sound = Sound {
                    decibels: -(bell as f32),
                    ..ringing_on()
                };

                (
                    &*name.clone().leak(),
                    at([bell as f64 * 0.1, 0.0, -8.0]).with(&sound),
                )
            })
            .chain([("wall", at([0.0, 0.0, -20.0]).with(&model("wall.glb")))]),
    );

    room.brings("wall.glb", a_box([40.0, 40.0, 0.4], [0.0; 3]));
    room.passes(true);

    let echoed: Vec<bool> = named
        .iter()
        .map(|name| !room.echoes(name).is_empty())
        .collect();

    assert!(echoed[..MOST_ECHOING].iter().all(|is_echoed| *is_echoed));
    assert!(echoed[MOST_ECHOING..].iter().all(|is_echoed| !is_echoed));
}

#[test]
fn a_sound_among_too_many_to_be_heard_at_once_still_learns_of_a_wall_put_before_it() {
    let named: Vec<String> = (0..3 * MOST_VOICES)
        .map(|bell| format!("bell-{bell}"))
        .collect();
    let mut room = Room::with(
        named
            .iter()
            .map(|name| {
                (
                    &*name.clone().leak(),
                    at([0.0, 0.0, -8.0]).with(&ringing_on()),
                )
            })
            .chain([("wall", at([0.0, 0.0, -4.0]).with(&model("wall.glb")))]),
    );

    room.passes_for(0.5);

    let are_open = named.iter().all(|name| room.let_through(name) == 1.0);

    room.brings("wall.glb", a_box([20.0, 20.0, 0.4], [0.0; 3]));
    room.passes_for(1.5);

    let are_shut = named.iter().all(|name| room.let_through(name) < 0.1);

    assert!(are_open);
    assert!(are_shut);
}

const HOUSES_A_SIDE: usize = 12;
const FROM_HOUSE_TO_HOUSE: f64 = 14.0;
const FRAMES_MEASURED: usize = 600;
const SIDES_OF_A_HOUSE: [([f64; 2], [f64; 3]); 5] = [
    ([0.0, -3.0], [6.0, 3.0, 0.3]),
    ([-3.0, 0.0], [0.3, 3.0, 6.0]),
    ([3.0, 0.0], [0.3, 3.0, 6.0]),
    ([-1.8, 3.0], [2.4, 3.0, 0.3]),
    ([1.8, 3.0], [2.4, 3.0, 0.3]),
];

fn a_town(sounds: usize, are_solid: bool) -> Vec<(String, Written)> {
    let middle = (HOUSES_A_SIDE as f64 - 1.0) / 2.0;
    let across = HOUSES_A_SIDE as f64 * FROM_HOUSE_TO_HOUSE;

    let ground = at([0.0, -0.5, 0.0]).with(&Solid {
        size: [across, 1.0, across],
        ..Solid::default()
    });
    let mut town = vec![("ground".to_owned(), ground)];

    for house in 0..HOUSES_A_SIDE * HOUSES_A_SIDE {
        let [x, z] = [house % HOUSES_A_SIDE, house / HOUSES_A_SIDE]
            .map(|step| (step as f64 - middle) * FROM_HOUSE_TO_HOUSE);

        for (side, ([aside, along], size)) in SIDES_OF_A_HOUSE.into_iter().enumerate() {
            let stands = at([x + aside, 1.5, z + along]);

            let wall = if are_solid {
                stands.with(&Solid {
                    size,
                    ..Solid::default()
                })
            } else {
                stands.with(&model(&format!("wall-{side}.glb")))
            };

            town.push((format!("house-{house}-{side}"), wall));
        }
    }

    for sound in 0..sounds {
        let house = sound * 7 % (HOUSES_A_SIDE * HOUSES_A_SIDE);
        let [x, z] = [house % HOUSES_A_SIDE, house / HOUSES_A_SIDE]
            .map(|step| (step as f64 - middle) * FROM_HOUSE_TO_HOUSE);

        town.push((
            format!("bell-{sound}"),
            at([x + (sound % 5) as f64, 1.2, z + (sound % 3) as f64 * 2.5]).with(&Sound {
                loops: true,
                decibels: 20.0,
                ..ringing()
            }),
        ));
    }

    town
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_many_sounds_in_a_town_cost_a_frame() {
    for (sounds, are_solid) in [1, 16, 64, 300]
        .into_iter()
        .flat_map(|sounds| [(sounds, true), (sounds, false)])
    {
        let named = a_town(sounds, are_solid);
        let mut room = Room::with(
            named
                .iter()
                .map(|(name, written)| (&*name.clone().leak(), written.clone())),
        );
        let mut spent = Vec::new();

        for (side, (_, size)) in SIDES_OF_A_HOUSE.into_iter().enumerate() {
            room.brings(
                &format!("wall-{side}.glb"),
                a_box(size.map(|metres| metres as f32), [0.0; 3]),
            );
        }

        room.passes(true);

        for frame in 0..FRAMES_MEASURED {
            let gone = frame as f64 / FRAMES_MEASURED as f64;
            let ears = Ears {
                at: DVec3::new(-60.0 + 120.0 * gone, 1.7, 5.0 + 3.0 * (gone * 20.0).sin()),
                ..EARS
            };
            let began = Instant::now();

            room.sounds.hear(
                &mut room.game.world,
                Some(&mut room.desk),
                (&ears, 1.0),
                &[],
                A_SIXTIETH_OF_A_SECOND,
            );
            spent.push(began.elapsed().as_secs_f64() * 1e3);
            room.mixer.fill(&mut [0.0; 1600]);
        }

        spent.sort_by(f64::total_cmp);
        println!(
            "{sounds} sounds, solids {are_solid}: {:.3} ms in the middle, {:.3} ms of a hundred the worst",
            spent[spent.len() / 2],
            spent[spent.len() * 99 / 100]
        );
    }
}

fn in_a_storm(weather: &Weather, storm: &Storm, walls: &[([f64; 3], [f64; 3])]) -> Room {
    const NAMES: [&str; 6] = ["one", "two", "three", "four", "five", "six"];

    let stormy = at([0.0; 3]).with(&Sound::default()).with(storm);
    let walls = walls.iter().zip(NAMES).map(|((middle, size), name)| {
        let wall = at(*middle).with(&Solid {
            size: *size,
            ..Solid::default()
        });

        (name, wall)
    });

    let mut room = Room::with(walls.chain([("storm", stormy)]));

    room.game
        .world
        .query_filtered::<Entity, With<Whole>>()
        .iter(&room.game.world)
        .next()
        .into_iter()
        .collect::<Vec<Entity>>()
        .into_iter()
        .for_each(|whole| {
            room.game.world.entity_mut(whole).insert(weather.clone());
        });

    room
}

fn settled(room: &mut Room) -> f32 {
    (0..80)
        .map(|_| room.passes(true))
        .skip(60)
        .fold(0.0, f32::max)
}

#[test]
fn rain_is_heard_as_hard_as_it_falls_and_dull_under_a_roof_with_walls_and_not_at_all_in_the_dry() {
    const CLOSED: [([f64; 3], [f64; 3]); 6] = [
        ([0.0, 3.0, 0.0], [8.0, 0.2, 8.0]),
        ([0.0, -3.0, 0.0], [8.0, 0.2, 8.0]),
        ([3.0, 0.0, 0.0], [0.2, 8.0, 8.0]),
        ([-3.0, 0.0, 0.0], [0.2, 8.0, 8.0]),
        ([0.0, 0.0, 3.0], [8.0, 8.0, 0.2]),
        ([0.0, 0.0, -3.0], [8.0, 8.0, 0.2]),
    ];

    let rains = |rain: f32| Weather {
        rain,
        ..Weather::default()
    };
    let heard = |rain: f32, walls: &[([f64; 3], [f64; 3])]| {
        settled(&mut in_a_storm(&rains(rain), &Storm::default(), walls))
    };
    let ground = &CLOSED[1..2];

    let [pours, drizzles, dry] = [1.0, 0.25, 0.0].map(|rain| heard(rain, ground));
    let within = heard(1.0, &CLOSED);

    assert!(dry < SILENT, "{dry}");
    assert!(drizzles > SILENT && drizzles < pours * 0.4, "{drizzles}");
    assert!(within > SILENT && within < pours * 0.35, "{within} {pours}");
}

#[test]
fn thunder_is_heard_again_after_each_flash_and_never_where_there_is_none() {
    let stormy = |flashes: f32| Weather {
        rain: 1.0,
        flashes,
        ..Weather::default()
    };
    let thunder = Storm {
        of: THUNDER.to_owned(),
        ..Storm::default()
    };

    let mut quiet = in_a_storm(&stormy(0.0), &thunder, &[]);
    let mut storm = in_a_storm(&stormy(4.0), &thunder, &[]);

    assert!((0..200).all(|_| quiet.passes(true) < SILENT));

    let mut claps = Vec::new();

    for step in 0..1600 {
        storm.passes(true);

        let came = storm.sounds.thunders.values().next().copied();

        if came.is_some() && claps.last().map(|(chance, _)| Some(*chance)) != Some(came) {
            claps.push((came.unwrap_or_default(), step));
        }
    }

    assert!((2..=12).contains(&claps.len()), "{claps:?}");
    assert!(storm.sound("storm").plays);
}

#[test]
fn a_sound_at_rest_is_silent_and_goes_on_from_where_it_was_once_it_wakes() {
    let mut room = Room::with([("bell", at([0.0, 0.0, -1.0]).with(&ringing()))]);

    let bell = room.entity("bell");

    for _ in 0..4 {
        assert!(room.passes(true) > 0.01);
    }

    room.game.world.entity_mut(bell).insert(Resting::default());
    room.passes(true);

    let at_rest: Vec<f32> = (0..20).map(|_| room.passes(true)).collect();
    let still_plays = room.sound("bell").plays;

    room.game.world.entity_mut(bell).remove::<Resting>();

    let woken: Vec<f32> = (0..14).map(|_| room.passes(true)).collect();
    let heard = woken.iter().filter(|heard| **heard > 0.01).count();

    assert!(at_rest.iter().all(|heard| *heard < SILENT), "{at_rest:?}");
    assert!(still_plays);
    assert!((4..=7).contains(&heard), "{woken:?}");
    assert!(!room.sound("bell").plays);
}

#[test]
fn a_sound_asked_for_at_rest_is_heard_whole_once_it_wakes_though_nothing_hears() {
    let mut room = Room::with([(
        "bell",
        at([0.0, 0.0, -1.0])
            .with(&ringing())
            .with(&Resting::default()),
    )]);

    let bell = room.entity("bell");

    for _ in 0..20 {
        room.passes(false);
    }

    let still_plays = room.sound("bell").plays;

    room.game.world.entity_mut(bell).remove::<Resting>();

    let first = room.passes(true);
    let heard = (0..20).filter(|_| room.passes(true) > 0.01).count();

    assert!(still_plays);
    assert!(first > 0.01);
    assert!(heard >= 8, "{heard}");
    assert!(!room.sound("bell").plays);
}
