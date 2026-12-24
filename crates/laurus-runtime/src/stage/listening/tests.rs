use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::Arc,
    time::Duration,
};

use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, Vec3};
use laurus_asset::{Joint, Morphing, Rig, rows_of};
use laurus_audio::{Desk, Ears, Mixer, desk_and_mixer};
use laurus_scene::{Id, Known, Scene};

use super::{HeardAt, Listening, says_it_alone};
use crate::{
    game::Game,
    motion::{Posture, Rigs},
    roots::Roots,
    sound::{Sound, Sounds},
    watch::Watcher,
};

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const RATE_OF_THE_BELL: u32 = 8000;
const SECONDS_OF_THE_BELL: u32 = 4;
const FRAMES_MIXED: usize = 800;
const SILENT: f32 = 1e-3;
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const RINGS: &str = "laurus = \"scene\"
version = 1

[entities.bell]
place.at = [0.0, 0.0, -1.0]
sound = { file = \"bell.wav\", plays = false }

[entities.guard]
model.file = \"guard.glb\"

[entities.greets]
parent = \"guard\"
sound = { file = \"bell.wav\", group = \"voices\", plays = false }

[entities.arrival]
cutscene = { lasts = 10.0 }

[entities.greeting]
parent = \"arrival\"
cue = { begins = 7.0, lasts = 2.0, of = \"greets\" }

[entities.rings]
parent = \"arrival\"
cue = { begins = 2.0, lasts = 3.0, of = \"bell\" }
";

fn a_bell() -> Vec<u8> {
    let frames = RATE_OF_THE_BELL * SECONDS_OF_THE_BELL;
    let bytes = frames * 2;

    let mut wave = Vec::new();

    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(36 + bytes).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16_u32.to_le_bytes());
    wave.extend_from_slice(&1_u16.to_le_bytes());
    wave.extend_from_slice(&1_u16.to_le_bytes());
    wave.extend_from_slice(&RATE_OF_THE_BELL.to_le_bytes());
    wave.extend_from_slice(&(RATE_OF_THE_BELL * 2).to_le_bytes());
    wave.extend_from_slice(&2_u16.to_le_bytes());
    wave.extend_from_slice(&16_u16.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&bytes.to_le_bytes());

    for frame in 0..frames {
        let sample = 0.5 * (frame as f32 * 0.7).sin();

        wave.extend_from_slice(&((sample * f32::from(i16::MAX)) as i16).to_le_bytes());
    }

    wave
}

struct Bench {
    folder: PathBuf,
    game: Game,
    sounds: Sounds,
    desk: Desk,
    mixer: Mixer,
    listening: Listening,
    cutscene: Entity,
}

impl Drop for Bench {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

impl Bench {
    fn new(named: &str) -> Self {
        let mut bench = Self::with_nothing_read(named);

        bench.sounds.bring(&["bell.wav".to_owned()].into());

        bench
    }

    fn with_nothing_read(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-listening-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("bell.wav"), a_bell()).expect("a bell");

        let mut game = Game::default();

        let scene = Scene::read(RINGS, game.registry()).expect("a scene");
        let roots = Roots::of(&folder.join("scene.toml"), None, Path::new(""));
        let watcher = Watcher::within(roots.clone());

        let sounds = Sounds::within(roots, &watcher);

        game.begin(&scene).expect("a world");
        game.stand();

        let (desk, mixer) = desk_and_mixer();
        let cutscene = game
            .world
            .resource::<Known>()
            .entity(&Id::new("arrival").expect("an id"))
            .expect("a cutscene");

        Self {
            folder,
            game,
            sounds,
            desk,
            mixer,
            listening: Listening::default(),
            cutscene,
        }
    }

    fn hears(&mut self, at: Option<(f64, bool)>) -> f32 {
        let at = at.map(|(seconds, goes)| HeardAt {
            cutscene: self.cutscene,
            seconds,
            goes,
        });

        self.listening.hears(
            (&mut self.game.world, &mut self.sounds),
            |_| None,
            Some(&mut self.desk),
            at,
            (&EARS, 1.0),
            A_FRAME,
        );

        let mut samples = vec![0.0; FRAMES_MIXED * 2];

        self.mixer.fill(&mut samples);

        let last = &samples[samples.len() / 2..];

        (last.iter().map(|sample| sample * sample).sum::<f32>() / last.len() as f32).sqrt()
    }

    fn voices(&self) -> usize {
        self.sounds.sounding().collect::<BTreeSet<_>>().len()
    }
}

#[test]
fn a_cue_is_heard_while_the_timeline_goes_from_where_it_is_and_only_as_long_as_it_lasts() {
    let mut bench = Bench::new("goes");
    let mut heard = Vec::new();

    for frame in 0..360 {
        let seconds = f64::from(frame) / 60.0;

        heard.push((seconds, bench.hears(Some((seconds, true)))));
    }

    let within = |from: f64, to: f64| {
        heard
            .iter()
            .filter(move |(at, _)| (from..to).contains(at))
            .map(|(_, loud)| *loud)
    };

    assert!(within(0.0, 1.9).all(|loud| loud < SILENT));
    assert!(within(2.1, 4.9).all(|loud| loud > 0.01));
    assert!(within(5.1, 6.0).all(|loud| loud < SILENT));

    bench.hears(Some((3.0, true)));
    bench.hears(Some((3.02, true)));

    assert!(bench.hears(Some((3.04, true))) > 0.01);

    for _ in 0..4 {
        bench.hears(Some((3.06, false)));
    }

    assert!(bench.hears(Some((3.06, false))) < SILENT);
}

#[test]
fn a_place_scrubbed_to_is_heard_for_a_moment_and_what_was_heard_never_piles_up() {
    let mut bench = Bench::new("scrubbed");

    assert!(bench.hears(Some((3.0, false))) < SILENT);

    for frame in 0..600 {
        let seconds = 3.5 + (f64::from(frame) * 0.37).sin();

        bench.hears(Some((seconds, false)));

        assert!(bench.voices() <= 1);
        assert!(bench.desk.voices_taken() <= 3);
    }

    assert!(bench.hears(Some((3.1, false))) > 0.01);

    for _ in 0..20 {
        bench.hears(Some((3.1, false)));
    }

    assert!(bench.hears(Some((3.1, false))) < SILENT);
    assert_eq!(bench.voices(), 0);
    assert_eq!(bench.desk.voices_taken(), 0);

    bench.hears(Some((3.6, false)));

    for _ in 0..12 {
        bench.hears(None);
    }

    assert!(bench.hears(None) < SILENT);
    assert_eq!(bench.desk.voices_taken(), 0);
}

#[test]
fn a_sound_is_read_before_its_cue_is_come_to_so_the_first_scrub_over_it_is_heard() {
    let mut bench = Bench::with_nothing_read("read-ahead");

    assert_eq!(bench.hears(Some((0.0, false))), 0.0);

    bench.sounds.wait_for_what_is_being_read();

    let heard = (0..6)
        .map(|_| bench.hears(Some((3.0, false))))
        .fold(0.0, f32::max);

    assert!(heard > SILENT, "{heard}");
}

#[test]
fn a_face_has_the_mouth_of_the_moment_a_timeline_stands_at_and_lets_go_of_it_past_the_line() {
    let mut bench = Bench::new("speaks");

    let guard = bench
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("guard").expect("an id"))
        .expect("a guard");

    bench.game.world.resource_mut::<Rigs>().keep(
        "guard.glb",
        &mut Arc::new(Rig {
            joints: vec![Joint {
                name: "head".to_owned(),
                under: None,
                rows: rows_of(&Affine3A::IDENTITY),
            }],
            morphs: vec![Morphing {
                name: "jawOpen".to_owned(),
                at_rest: 0.0,
                joint: 0,
            }],
            ..Rig::default()
        }),
    );

    let mut opens_at = |seconds: f64| {
        for _ in 0..30 {
            bench.hears(Some((seconds, false)));
            bench.sounds.wait_for_what_is_being_read();
            bench.game.stand();
        }

        bench
            .game
            .world
            .get::<Posture>(guard)
            .map(|posture| posture.weights()[0])
            .expect("a posture")
    };

    let rings = opens_at(8.0);
    let again = opens_at(8.0);

    assert!(rings > 0.02, "{rings}");
    assert_eq!(rings, again);
    assert_eq!(opens_at(6.5), 0.0);
    assert!((opens_at(8.0) - rings).abs() < 1e-5);
    assert_eq!(opens_at(9.5), 0.0);
}

#[test]
fn a_line_is_said_alone_from_where_it_is_and_falls_silent_past_its_end() {
    let mut bench = Bench::new("said-alone");
    let voice = Sound {
        file: "bell.wav".to_owned(),
        everywhere: true,
        group: "voices".to_owned(),
        ..Sound::default()
    };

    let mut says = |seconds: f64| {
        says_it_alone(
            (&mut bench.game.world, &mut bench.sounds),
            Some(&mut bench.desk),
            (&voice, seconds),
            (&EARS, 1.0),
            A_FRAME,
        );

        let mut samples = vec![0.0; FRAMES_MIXED * 2];

        bench.mixer.fill(&mut samples);

        samples[samples.len() / 2..]
            .iter()
            .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()))
    };

    let begun = (0..12)
        .map(|frame| says(f64::from(frame) / 60.0))
        .fold(0.0, f32::max);
    let later = (0..12)
        .map(|frame| says(3.0 + f64::from(frame) / 60.0))
        .fold(0.0, f32::max);
    let past = (0..12).map(|_| says(4.5)).last().expect("a frame");

    assert!(begun > 0.01, "{begun}");
    assert!(later > 0.01, "{later}");
    assert!(past < SILENT, "{past}");

    for _ in 0..4 {
        bench.hears(None);
    }

    assert_eq!(bench.desk.voices_taken(), 0);
}
