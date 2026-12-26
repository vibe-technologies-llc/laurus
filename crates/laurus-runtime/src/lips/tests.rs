use std::{
    env,
    f32::consts::TAU,
    fs,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, world::Mut};
use glam::{Affine3A, DVec3, Vec3};
use laurus_asset::{Between, Clip, Joint, Morphing, Rig, Weighing, rows_of};
use laurus_audio::{Ears, Mouth, Piece};
use laurus_platform::{Event, Key, Press};
use laurus_scene::{Clock, Id, Known, Registry, Scene};

use super::{Faces, Lips, families::Speaks};
use crate::{
    films::{Video, said_in_a_film},
    game::{Bound, Game},
    motion::{Posture, Rigs},
    roots::Roots,
    sound::{GoesWhenHeard, PlayedBy, Sound, Sounds, groups::SoundGroups, recorded_at},
    voices::{Voices, tests::asked},
    watch::Watcher,
};

const RATE: u32 = 16_000;
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const PITCH: f32 = 125.0;
const HIGHEST_HARMONIC: u32 = 60;
const HIGHER_IN_EVERY_VOWEL: [f32; 5] = [3500.0, 4500.0, 5500.0, 6500.0, 7500.0];
const AH: Said = Some([750.0, 1200.0, 2500.0]);
const EE: Said = Some([300.0, 2250.0, 2950.0]);
const OO: Said = Some([320.0, 850.0, 2250.0]);
const QUIET: Said = None;
const SAID: [(f32, Said); 7] = [
    (0.3, QUIET),
    (0.5, AH),
    (0.5, EE),
    (0.5, OO),
    (0.6, QUIET),
    (0.6, AH),
    (0.4, QUIET),
];
const SAID_IN_GERMAN: [(f32, Said); 2] = [(1.0, OO), (2.4, QUIET)];
const LONGER_IN_GERMAN: [(f32, Said); 2] = [(4.4, OO), (0.2, QUIET)];
const CUE_IS_OVER_AT: f64 = 4.4;
const IN_AH: f64 = 0.6;
const IN_EE: f64 = 1.1;
const IN_OO: f64 = 1.6;
const IN_THE_PAUSE: f64 = 2.2;
const FIVE: [&str; 5] = ["aa", "ih", "ou", "ee", "oh"];
const TALKS: &str = r#"
[entities.guard]
model.file = "face.glb"

[entities.voice]
parent = "guard"
sound = { file = "voice.wav", group = "voices" }
"#;

const ARRIVES: &str = r#"
[entities.guard]
model.file = "face.glb"

[entities.voice]
parent = "guard"
sound = { file = "voice.wav", group = "voices", plays = false }

[entities.arrival]
cutscene = { plays = true, lasts = 6.0 }

[entities.greets]
parent = "arrival"
cue = { begins = 1.0, lasts = 3.0, of = "voice" }
"#;

const SHOWN: &str = r#"
[entities.guard]
model.file = "face.glb"

[entities.screen]
parent = "guard"
video = { file = "cut.webm" }
"#;

const SHOWN_ELSEWHERE: &str = r#"
[entities.guard]
model.file = "face.glb"

[entities.screen]
place = {}
video = { file = "cut.webm" }
"#;

type Said = Option<[f32; 3]>;

static BENCHES: AtomicU32 = AtomicU32::new(0);

struct Bench {
    folder: PathBuf,
    game: Game,
    sounds: Sounds,
}

impl Drop for Bench {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn resounds(hertz: f32, at: f32) -> f32 {
    let wide = 60.0 + at * 0.05;
    let square = at * at;

    square / ((square - hertz * hertz).powi(2) + (wide * hertz).powi(2)).sqrt()
}

fn voiced(said: &[(f32, Said)]) -> Vec<f32> {
    let mut samples = Vec::new();

    for (lasts, said) in said {
        let harmonics: Vec<(f32, f32)> = (1..=HIGHEST_HARMONIC)
            .map(|harmonic| harmonic as f32 * PITCH)
            .map(|hertz| {
                let through = said.map_or(0.0, |said| {
                    said.into_iter()
                        .chain(HIGHER_IN_EVERY_VOWEL)
                        .map(|at| resounds(hertz, at))
                        .product::<f32>()
                });

                (hertz, 0.02 * through * PITCH / hertz)
            })
            .collect();

        for _ in 0..(lasts * RATE as f32) as u32 {
            let seconds = samples.len() as f32 / RATE as f32;

            samples.push(
                harmonics
                    .iter()
                    .map(|(hertz, loud)| loud * (seconds * hertz * TAU).sin())
                    .sum(),
            );
        }
    }

    samples
}

fn wave(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;

    let mut wave = Vec::new();

    wave.extend(b"RIFF");
    wave.extend((36 + bytes).to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16_u32.to_le_bytes());
    wave.extend([1_u16, 1].iter().flat_map(|of| of.to_le_bytes()));
    wave.extend([RATE, RATE * 2].iter().flat_map(|of| of.to_le_bytes()));
    wave.extend([2_u16, 16].iter().flat_map(|of| of.to_le_bytes()));
    wave.extend(b"data");
    wave.extend(bytes.to_le_bytes());
    wave.extend(
        samples.iter().flat_map(|sample| {
            ((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes()
        }),
    );

    wave
}

fn joint(name: &str, under: Option<u32>, at: Vec3) -> Joint {
    Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_translation(at)),
    }
}

fn with_shapes(shapes: &[&str]) -> Rig {
    Rig {
        joints: vec![joint("head", None, Vec3::Y)],
        morphs: shapes
            .iter()
            .map(|name| Morphing {
                name: (*name).to_owned(),
                at_rest: 0.0,
                joint: 0,
            })
            .collect(),
        ..Rig::default()
    }
}

fn with_a_jaw(jaw: &str) -> Rig {
    Rig {
        joints: vec![
            joint("mixamorig:Head", None, Vec3::Y),
            joint("jaw_upper", Some(0), Vec3::ZERO),
            joint(jaw, Some(0), Vec3::ZERO),
            joint("chin", Some(2), Vec3::Z),
        ],
        ..Rig::default()
    }
}

fn shape_of(mouth: Mouth, shapes: &[&str], lips: &Lips) -> Option<Vec<f32>> {
    let speaks = Speaks::of(&with_shapes(shapes), lips)?;

    let mut weights = vec![0.0; shapes.len()];

    for (morph, weight) in speaks.weights(mouth) {
        weights[morph] = weight;
    }

    Some(weights)
}

fn most_of<'a>(mouth: Mouth, shapes: &[&'a str]) -> &'a str {
    let weights = shape_of(mouth, shapes, &Lips::default()).expect("a face that speaks");

    shapes
        .iter()
        .zip(&weights)
        .max_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(name, _)| *name)
        .expect("a shape")
}

fn mouth(shaped: impl FnOnce(&mut Mouth)) -> Mouth {
    let mut mouth = Mouth {
        speaks: 1.0,
        ..Mouth::REST
    };

    shaped(&mut mouth);

    mouth
}

impl Bench {
    fn with(entities: &str, rigs: &[(&str, Rig)]) -> Self {
        let scene = Scene::read(
            &format!("laurus = \"scene\"\nversion = 1\n{entities}"),
            Game::default().registry(),
        )
        .expect("a scene");

        Self::of(&scene, rigs)
    }

    fn of(scene: &Scene, rigs: &[(&str, Rig)]) -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-lips-{}-{}",
            process::id(),
            BENCHES.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("voice.wav"), wave(&voiced(&SAID))).expect("a voice");

        let mut game = Game::default();

        let roots = Roots::of(&folder.join("scene.toml"), None, Path::new(""));
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots, &watcher);

        sounds.bring(&["voice.wav".to_owned()].into());

        for (file, rig) in rigs {
            game.world
                .resource_mut::<Rigs>()
                .keep(file, &mut Arc::new(rig.clone()));
        }

        game.begin(scene).expect("a world");

        Self {
            folder,
            game,
            sounds,
        }
    }

    fn is_also_said_in_german(&mut self, said: &[(f32, Said)]) {
        fs::write(self.folder.join("voice.de.wav"), wave(&voiced(said))).expect("a voice");

        let roots = Roots::of(&self.folder.join("scene.toml"), None, Path::new(""));

        self.sounds = Sounds::within(roots.clone(), &Watcher::within(roots));
        self.is_heard_in(Some("de"));
        self.sounds.is_heard_in(asked(Some("de")));
        self.sounds.bring(&["voice.wav".to_owned()].into());
    }

    fn is_heard_in(&mut self, language: Option<&'static str>) {
        self.game.world.insert_resource(asked(language));
    }

    fn talking() -> Self {
        Self::with(TALKS, &[("face.glb", with_shapes(&FIVE))])
    }

    fn passes(&mut self, passed: Duration) {
        self.game.advance(passed);
        self.sounds
            .hear(&mut self.game.world, None, (&EARS, 1.0), &[], passed);
        self.sounds.wait_for_what_is_being_read();
    }

    fn goes_on_for(&mut self, seconds: f64, frames_a_second: u32) {
        let frame = Duration::from_secs(1) / frames_a_second;

        for _ in 0..(seconds * f64::from(frames_a_second)).round() as u32 {
            self.passes(frame);
        }
    }

    fn entity(&self, name: &str) -> Entity {
        self.game
            .world
            .resource::<Known>()
            .entity(&id(name))
            .expect("it is known")
    }

    fn sound(&mut self) -> Mut<'_, Sound> {
        let voice = self.entity("voice");

        self.game.world.get_mut(voice).expect("a sound")
    }

    fn weights(&self, name: &str) -> Vec<f32> {
        self.game
            .world
            .get::<Posture>(self.entity(name))
            .map(|posture| posture.weights().to_vec())
            .unwrap_or_default()
    }

    fn says_anything(&self, name: &str) -> bool {
        self.weights(name).iter().any(|weight| *weight > 0.1)
    }

    fn chin_falls(&self, name: &str) -> f32 {
        let posture = self
            .game
            .world
            .get::<Posture>(self.entity(name))
            .expect("a posture");

        Vec3::Y.y - posture.joint(3).expect("a chin").translation.y
    }

    fn is_working_out_mouths(&self) -> bool {
        !self.game.world.resource::<Faces>().speaking.is_empty()
    }

    fn written(&mut self) -> Scene {
        self.game
            .world
            .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
    }
}

fn farthest(one: &[f32], other: &[f32]) -> f32 {
    assert_eq!(one.len(), other.len());

    one.iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_face_of_every_family_of_names_takes_the_shape_that_is_said() {
    let ah = mouth(|mouth| mouth.open = 1.0);
    let ee = mouth(|mouth| mouth.wide = 1.0);
    let oo = mouth(|mouth| mouth.round = 1.0);
    let eh = mouth(|mouth| (mouth.open, mouth.wide) = (0.5, 0.5));
    let oh = mouth(|mouth| (mouth.open, mouth.round) = (0.5, 0.5));
    let lips_meet = mouth(|mouth| mouth.closed = 1.0);
    let on_the_teeth = mouth(|mouth| mouth.teeth = 1.0);
    let hisses = mouth(|mouth| mouth.hiss = 1.0);

    let oculus = [
        "Wolf3D.viseme_sil",
        "Wolf3D.viseme_PP",
        "Wolf3D.viseme_FF",
        "Wolf3D.viseme_nn",
        "Wolf3D.viseme_SS",
        "Wolf3D.viseme_aa",
        "Wolf3D.viseme_E",
        "Wolf3D.viseme_I",
        "Wolf3D.viseme_O",
        "Wolf3D.viseme_U",
    ];

    let of_oculus = [ah, ee, oo, eh, oh, lips_meet, on_the_teeth, hisses]
        .map(|mouth| most_of(mouth, &oculus).replace("Wolf3D.viseme_", ""));

    assert_eq!(of_oculus, ["aa", "I", "U", "E", "O", "PP", "FF", "SS"]);

    for five in [
        FIVE,
        ["A", "I", "U", "E", "O"],
        [
            "Face.M_F00_000_Fcl_MTH_A",
            "Face.M_F00_000_Fcl_MTH_I",
            "Face.M_F00_000_Fcl_MTH_U",
            "Face.M_F00_000_Fcl_MTH_E",
            "Face.M_F00_000_Fcl_MTH_O",
        ],
    ] {
        assert_eq!(
            [ah, ee, oo, eh, oh].map(|mouth| most_of(mouth, &five)),
            five
        );
        assert_eq!(
            shape_of(lips_meet, &five, &Lips::default()),
            Some(vec![0.0; 5])
        );
    }

    let letters = ["A", "B", "C", "D", "E", "F", "G", "H", "X"];

    assert_eq!(
        [lips_meet, hisses, eh, ah, oh, oo, on_the_teeth].map(|mouth| most_of(mouth, &letters)),
        ["A", "B", "C", "D", "E", "F", "G"]
    );
}

#[test]
fn a_face_with_the_shapes_of_a_tracked_one_puts_a_mouth_together_of_several() {
    let shapes = [
        "jawOpen",
        "mouthPucker",
        "mouthStretch_L",
        "mouthStretchRight",
        "mouthPressLeft",
        "mouthSmileLeft",
        "browInnerUp",
    ];
    let shaped = |mouth| {
        let weights = shape_of(mouth, &shapes, &Lips::default()).expect("a face that speaks");

        <[f32; 7]>::try_from(weights).expect("a weight of each")
    };

    let ah = shaped(mouth(|mouth| mouth.open = 1.0));
    let ee = shaped(mouth(|mouth| mouth.wide = 1.0));
    let oo = shaped(mouth(|mouth| mouth.round = 1.0));
    let lips_meet = shaped(mouth(|mouth| mouth.closed = 1.0));

    assert!(ah[0] > 0.5 && ah[1..].iter().all(|other| *other == 0.0));
    assert!(ee[2] > 0.3 && (ee[2] - ee[3]).abs() < 1e-6 && ee[0] < 0.2);
    assert!(oo[1] > 0.5 && oo[0] < 0.3 && oo[2] == 0.0);
    assert!(lips_meet[4] > 0.3 && lips_meet[0] == 0.0);
    assert!(
        [ah, ee, oo, lips_meet]
            .iter()
            .all(|shaped| shaped[5..] == [0.0; 2])
    );
}

#[test]
fn a_model_whose_shapes_have_nothing_to_do_with_speaking_does_not_speak() {
    let none_said = Lips::default();

    assert!(
        Speaks::of(
            &with_shapes(&["smile", "blink", "a", "muscular"]),
            &none_said
        )
        .is_none()
    );
    assert!(Speaks::of(&with_shapes(&[]), &none_said).is_none());
    assert!(Speaks::of(&with_a_jaw("Jaw_end"), &none_said).is_none());
    assert!(Speaks::of(&with_a_jaw("Armature|LowerJaw"), &none_said).is_some());
}

#[test]
fn a_face_says_by_a_part_which_shapes_are_its_own() {
    let lips = Lips {
        open: "maul auf: 0.8, zunge: 0.25".to_owned(),
        round: "schnute".to_owned(),
        ..Lips::default()
    };
    let shapes = ["maul auf", "zunge", "schnute", "nase"];
    let ah = mouth(|mouth| mouth.open = 1.0);
    let oo = mouth(|mouth| mouth.round = 1.0);

    assert_eq!(shape_of(ah, &shapes, &Lips::default()), None);
    assert_eq!(
        shape_of(ah, &shapes, &lips),
        Some(vec![0.8, 0.25, 0.0, 0.0])
    );
    assert_eq!(shape_of(oo, &shapes, &lips), Some(vec![0.0, 0.0, 1.0, 0.0]));

    let of_a_family = Lips {
        open: "roars".to_owned(),
        ..Lips::default()
    };
    let with_one_more = [FIVE.as_slice(), &["roars"]].concat();

    let weights = shape_of(ah, &with_one_more, &of_a_family).expect("a face that speaks");

    assert!(weights[5] > 0.9 && weights[0] == 0.0, "{weights:?}");
}

#[test]
fn shapes_said_over_and_over_are_heeded_so_many_times_and_no_more() {
    let lips = Lips {
        open: "roars: 0.5,".repeat(100_000),
        ..Lips::default()
    };
    let ah = mouth(|mouth| mouth.open = 1.0);

    assert_eq!(shape_of(ah, &["roars"], &lips), Some(vec![32.0]));
}

#[test]
fn a_figure_takes_the_shapes_of_what_its_voice_says_and_shuts_its_mouth_when_it_is_quiet() {
    let mut bench = Bench::talking();

    bench.goes_on_for(IN_AH, 60);

    let ah = bench.weights("guard");

    bench.goes_on_for(IN_EE - IN_AH, 60);

    let ee = bench.weights("guard");

    bench.goes_on_for(IN_OO - IN_EE, 60);

    let oo = bench.weights("guard");

    bench.goes_on_for(IN_THE_PAUSE - IN_OO, 60);

    let quiet = bench.weights("guard");

    assert!(ah[0] > 0.5 && ah[1] + ah[2] < 0.2, "{ah:?}");
    assert!(ee[1] > 0.45 && ee[0] + ee[2] < 0.3, "{ee:?}");
    assert!(oo[2] > 0.45 && oo[0] + oo[1] < 0.3, "{oo:?}");
    assert!(quiet.iter().all(|weight| *weight < 0.02), "{quiet:?}");
}

#[test]
fn a_mouth_is_shaped_the_same_at_any_frame_rate() {
    let watched = [30, 60, 144].map(|frames_a_second| {
        let mut bench = Bench::talking();

        (0..18)
            .map(|_| {
                bench.goes_on_for(1.0 / 6.0, frames_a_second);
                bench.weights("guard")
            })
            .collect::<Vec<_>>()
    });

    for (at, slowest) in watched[0].iter().enumerate() {
        assert!(farthest(slowest, &watched[1][at]) < 0.02, "{at}");
        assert!(farthest(slowest, &watched[2][at]) < 0.02, "{at}");
    }

    assert!(watched[0].iter().any(|weights| weights[0] > 0.5));
}

#[test]
fn lips_say_what_is_heard_and_go_over_to_another_language_in_the_middle_of_a_line() {
    for frames_a_second in [30, 60, 144] {
        let mut bench = Bench::talking();

        bench.is_also_said_in_german(&SAID_IN_GERMAN);
        bench.goes_on_for(IN_AH, frames_a_second);

        let oo = bench.weights("guard");

        bench.is_heard_in(Some("en"));
        bench.goes_on_for(IN_EE - IN_AH, frames_a_second);

        let ee = bench.weights("guard");

        assert!(oo[2] > 0.45 && oo[0] + oo[1] < 0.3, "{oo:?}");
        assert!(ee[1] > 0.45 && ee[0] + ee[2] < 0.3, "{ee:?}");
    }
}

#[test]
fn a_line_longer_in_a_language_is_spoken_past_its_cue_and_a_skip_shuts_the_mouth() {
    let face = [("face.glb", with_shapes(&FIVE))];
    let as_long_as_the_line = ARRIVES.replace("lasts = 3.0", "lasts = 3.4");

    for frames_a_second in [30, 60, 144] {
        let mut said_out = Bench::with(&as_long_as_the_line, &face);
        let mut skipped = Bench::with(&as_long_as_the_line, &face);

        for bench in [&mut said_out, &mut skipped] {
            bench.is_also_said_in_german(&LONGER_IN_GERMAN);
            bench.goes_on_for(CUE_IS_OVER_AT + 0.4, frames_a_second);

            assert!(!bench.sound().plays);
            assert!(bench.weights("guard")[2] > 0.4);
        }

        skipped
            .game
            .world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::Key {
                key: Key::Enter,
                press: Press::Pressed,
            });
        said_out.goes_on_for(0.3, frames_a_second);
        skipped.goes_on_for(0.3, frames_a_second);

        assert!(said_out.weights("guard")[2] > 0.4);
        assert_eq!(skipped.weights("guard"), [0.0; 5]);

        said_out.goes_on_for(1.5, frames_a_second);

        assert_eq!(said_out.weights("guard"), [0.0; 5]);
    }
}

#[test]
fn a_paused_world_holds_the_mouth_and_one_at_half_its_pace_moves_it_half_as_fast() {
    let mut whole = Bench::talking();
    let mut slowed = Bench::talking();

    slowed.game.world.resource_mut::<Clock>().pace = 0.5;
    whole.goes_on_for(IN_EE, 60);
    slowed.goes_on_for(IN_EE * 2.0, 60);

    let ee = whole.weights("guard");

    assert!(ee[1] > 0.45, "{ee:?}");
    assert!(farthest(&ee, &slowed.weights("guard")) < 0.03);

    whole.game.world.resource_mut::<Clock>().is_paused = true;
    whole.passes(A_SIXTIETH);

    let paused = whole.weights("guard");

    whole.goes_on_for(1.0, 60);

    assert_eq!(whole.weights("guard"), paused);
    assert!(farthest(&ee, &paused) < 0.05);

    whole.game.world.resource_mut::<Clock>().is_paused = false;
    whole.goes_on_for(IN_OO - IN_EE, 60);

    assert!(whole.weights("guard")[2] > 0.45);
}

#[test]
fn a_mouth_follows_a_voice_heard_quicker() {
    let mut bench = Bench::talking();

    bench.sound().pitch = 2.0;
    bench.goes_on_for(IN_OO / 2.0, 60);

    let oo = bench.weights("guard");

    assert!(oo[2] > 0.45, "{oo:?}");
}

#[test]
fn a_mouth_is_let_go_smoothly_when_its_voice_is_cut_short() {
    let mut bench = Bench::talking();

    bench.goes_on_for(IN_AH, 60);

    let mut was = bench.weights("guard")[0];

    bench.sound().plays = false;

    let mut frames = 0;

    while bench.is_working_out_mouths() {
        bench.passes(A_SIXTIETH);

        let is = bench.weights("guard")[0];

        assert!(was - is < 0.2, "it snaps shut from {was} to {is}");

        was = is;
        frames += 1;
    }

    bench.passes(A_SIXTIETH);

    assert!((5..12).contains(&frames), "{frames}");
    assert_eq!(bench.weights("guard"), [0.0; 5]);
}

#[test]
fn a_voice_moves_the_nearest_face_above_it_and_none_where_it_could_be_either_of_two() {
    let entities = r#"
[entities.crew]
place = {}

[entities.one]
parent = "crew"
model.file = "body.glb"

[entities.head]
parent = "one"
model.file = "face.glb"

[entities.hand]
parent = "one"
place = {}

[entities.two]
parent = "crew"
model.file = "face.glb"

[entities.voice]
parent = "WHERE"
sound = { file = "voice.wav", group = "voices" }
"#;
    let who_speaks = |hangs_from: &str| {
        let mut bench = Bench::with(
            &entities.replace("WHERE", hangs_from),
            &[
                ("face.glb", with_shapes(&FIVE)),
                ("body.glb", with_shapes(&["muscular"])),
            ],
        );

        bench.goes_on_for(IN_AH, 60);
        ["head", "two"].map(|name| bench.says_anything(name))
    };

    assert_eq!(who_speaks("one"), [true, false]);
    assert_eq!(who_speaks("hand"), [true, false]);
    assert_eq!(who_speaks("two"), [false, true]);
    assert_eq!(who_speaks("crew"), [false, false]);
}

#[test]
fn every_part_of_one_walker_that_has_a_mouth_speaks() {
    let mut bench = Bench::with(
        r#"
[entities.guard]
walker = {}
sound = { file = "voice.wav", group = "voices" }

[entities.skin]
parent = "guard"
model.file = "face.glb"

[entities.beard]
parent = "guard"
model.file = "beard.glb"
"#,
        &[
            ("face.glb", with_shapes(&FIVE)),
            ("beard.glb", with_shapes(&["jawOpen"])),
        ],
    );

    bench.goes_on_for(IN_AH, 60);

    assert!(bench.says_anything("skin"));
    assert!(bench.says_anything("beard"));
}

#[test]
fn what_a_face_that_speaks_wears_speaks_with_it() {
    let mut bench = Bench::with(
        &format!("{TALKS}\n[entities.beard]\nparent = \"guard\"\nmodel.file = \"beard.glb\"\n"),
        &[
            ("face.glb", with_shapes(&FIVE)),
            ("beard.glb", with_shapes(&["jawOpen"])),
        ],
    );

    bench.goes_on_for(IN_AH, 60);

    assert!(bench.says_anything("guard"));
    assert!(bench.says_anything("beard"));
}

#[test]
fn a_sound_that_says_whose_it_is_moves_their_lips_from_anywhere_and_others_none() {
    let speaks = |sound: &str| {
        let mut bench = Bench::with(
            &format!(
                "[entities.guard]\nmodel.file = \"face.glb\"\n\n[entities.radio]\nplace = {{}}\nsound = {{ file = \"voice.wav\", {sound} }}\n"
            ),
            &[("face.glb", with_shapes(&FIVE))],
        );

        bench.goes_on_for(IN_AH, 60);
        bench.says_anything("guard")
    };

    assert!(speaks("said_by = \"guard\""));
    assert!(speaks("said_by = \"guard\", group = \"music\""));
    assert!(!speaks("group = \"voices\""));
    assert!(!speaks("said_by = \"nobody\", group = \"voices\""));

    let mut bench = Bench::talking();

    bench.sound().group = "effects".to_owned();
    bench.goes_on_for(IN_AH, 60);

    assert!(!bench.says_anything("guard"));
}

#[test]
fn a_sound_of_a_group_of_ones_own_that_is_of_voices_moves_the_lips_above_it_and_no_other() {
    let speaks = |group: &str| {
        let mut bench = Bench::with(
            &format!(
                "[entities.guard]\nmodel.file = \"face.glb\"\n\n[entities.radio]\nparent = \"guard\"\nsound = {{ file = \"voice.wav\", group = \"{group}\" }}\n"
            ),
            &[("face.glb", with_shapes(&FIVE))],
        );
        let said = [("handset", "voices"), ("motor", "effects")]
            .map(|(name, of)| (name.to_owned(), of.to_owned()));

        bench
            .game
            .world
            .insert_resource(SoundGroups::of(&said.into_iter().collect()));
        bench.goes_on_for(IN_AH, 60);
        bench.says_anything("guard")
    };

    assert!(speaks("handset"));
    assert!(!speaks("motor"));
}

#[test]
fn a_line_a_script_plays_is_said_by_who_played_it() {
    let mut bench = Bench::with(
        "[entities.guard]\nmodel.file = \"face.glb\"\n",
        &[("face.glb", with_shapes(&FIVE))],
    );

    let guard = bench.entity("guard");
    let stands = *bench
        .game
        .world
        .get::<laurus_scene::Standing>(guard)
        .expect("it stands");

    bench.game.world.spawn((
        stands,
        Sound {
            file: "voice.wav".to_owned(),
            group: "voices".to_owned(),
            ..Sound::default()
        },
        GoesWhenHeard,
        PlayedBy(guard),
    ));
    bench.goes_on_for(IN_AH, 60);

    assert!(bench.weights("guard")[0] > 0.5);

    bench.goes_on_for(4.0, 60);

    assert_eq!(bench.weights("guard"), [0.0; 5]);
    assert!(!bench.is_working_out_mouths());
}

#[test]
fn a_voice_speaks_over_a_clip_and_a_shape_set_by_hand_is_over_both() {
    let mut face = with_shapes(&["aa", "ih", "ou", "ee", "oh", "smile"]);

    face.clips.push(Clip {
        name: "grins".to_owned(),
        seconds: 10.0,
        tracks: Vec::new(),
        weighings: [2, 5]
            .map(|morph| Weighing {
                morph,
                between: Between::Straight,
                seconds: vec![0.0, 10.0],
                keys: vec![0.7, 0.7],
            })
            .into(),
        turnings: Vec::new(),
        swappings: Vec::new(),
    });

    let shown = |more: &str| {
        let mut bench = Bench::with(
            &format!("{TALKS}\n{more}").replace(
                "[entities.voice]",
                "motion.clip = \"grins\"\n\n[entities.voice]",
            ),
            &[("face.glb", face.clone())],
        );

        bench.goes_on_for(IN_AH, 60);

        let speaks = bench.weights("guard");

        bench.goes_on_for(6.0, 60);

        (speaks, bench.weights("guard"))
    };

    let (speaks, after) = shown("");
    let (half, _) = shown("[entities.guard.lips]\nshare = 0.5\n");
    let (by_hand, _) =
        shown("[entities.held]\nparent = \"guard\"\nmorph = { name = \"aa\", weight = 0.1 }\n");

    assert!(speaks[0] > 0.5 && speaks[2] < 0.1, "{speaks:?}");
    assert!((speaks[5] - 0.7).abs() < 1e-4, "{speaks:?}");
    assert!(
        after[0] < 1e-4 && (after[2] - 0.7).abs() < 1e-4,
        "{after:?}"
    );
    assert!((half[0] - speaks[0] * 0.5).abs() < 0.01, "{half:?}");
    assert!((by_hand[0] - 0.1).abs() < 1e-4, "{by_hand:?}");
    assert!(by_hand[2] < 0.1, "{by_hand:?}");
}

#[test]
fn a_jaw_alone_opens_with_what_is_said_and_shuts() {
    let mut bench = Bench::with(TALKS, &[("face.glb", with_a_jaw("mixamorig:Jaw"))]);

    bench.passes(A_SIXTIETH);

    let shut = bench.chin_falls("guard");

    bench.goes_on_for(IN_AH, 60);

    let ah = bench.chin_falls("guard");

    bench.goes_on_for(IN_EE - IN_AH, 60);

    let ee = bench.chin_falls("guard");

    bench.goes_on_for(IN_THE_PAUSE - IN_EE, 60);

    assert!(shut.abs() < 1e-5, "{shut}");
    assert!((0.1..0.25).contains(&ah), "{ah}");
    assert!((0.01..ah * 0.6).contains(&ee), "{ee} of {ah}");
    assert!(bench.chin_falls("guard").abs() < 5e-3);
}

#[test]
fn a_voice_none_can_speak_costs_no_working_out() {
    let mut mute = Bench::with(TALKS, &[("face.glb", with_shapes(&["smile"]))]);
    let mut speaks = Bench::talking();

    mute.goes_on_for(IN_AH, 60);
    speaks.goes_on_for(IN_AH, 60);

    assert!(!mute.is_working_out_mouths());
    assert!(speaks.is_working_out_mouths());
    assert!(mute.sounds.bytes() < speaks.sounds.bytes());
}

#[test]
fn a_line_of_a_cutscene_is_spoken_kept_halfway_and_skipped_with_the_mouth_shut() {
    let face = [("face.glb", with_shapes(&FIVE))];

    let mut watched = Bench::with(ARRIVES, &face);

    watched.goes_on_for(0.9, 60);

    assert!(!watched.says_anything("guard"));

    watched.goes_on_for(0.1 + IN_AH, 60);

    let halfway = watched.written();
    let text = halfway.written(watched.game.registry());
    let read = Scene::read(&text, watched.game.registry()).expect("a scene");

    let mut again = Bench::of(&read, &face);

    assert!(watched.weights("guard")[0] > 0.5);

    watched.goes_on_for(IN_EE - IN_AH, 60);
    again.goes_on_for(IN_EE - IN_AH, 60);

    let ee = watched.weights("guard");

    assert!(ee[1] > 0.45, "{ee:?}");
    assert!(farthest(&ee, &again.weights("guard")) < 0.05);

    watched
        .game
        .world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key {
            key: Key::Enter,
            press: Press::Pressed,
        });
    watched.goes_on_for(0.3, 60);

    assert_eq!(watched.weights("guard"), [0.0; 5]);
    assert!(!watched.is_working_out_mouths());
}

#[test]
#[ignore = "it measures, and what it measures is told and not judged"]
fn what_ten_faces_speaking_cost_a_frame() {
    let figures = |sound: &str| -> String {
        (0..10)
            .map(|number| {
                format!(
                    "[entities.guard-{number}]\nmodel.file = \"face.glb\"\nsound = {{ file = \"voice.wav\", loops = true, group = \"{sound}\" }}\n\n"
                )
            })
            .collect()
    };
    let tracked: Vec<String> = [
        "jawOpen",
        "mouthFunnel",
        "mouthPucker",
        "mouthStretchLeft",
        "mouthStretchRight",
        "mouthLowerDownLeft",
        "mouthLowerDownRight",
        "mouthUpperUpLeft",
        "mouthUpperUpRight",
        "mouthRollLower",
        "mouthRollUpper",
        "mouthPressLeft",
        "mouthPressRight",
    ]
    .map(str::to_owned)
    .into_iter()
    .chain((0..39).map(|other| format!("other{other}")))
    .collect();
    let tracked: Vec<&str> = tracked.iter().map(String::as_str).collect();
    let rigs = [("face.glb", with_shapes(&tracked))];

    let mut benches = ["effects", "voices"].map(|group| Bench::with(&figures(group), &rigs));
    let mut took = [Vec::new(), Vec::new()];

    for bench in &mut benches {
        bench.goes_on_for(1.0, 60);
    }

    for _ in 0..2000 {
        for (bench, took) in benches.iter_mut().zip(&mut took) {
            let began = Instant::now();

            bench.passes(A_SIXTIETH);
            took.push(began.elapsed());
        }
    }

    for (of, took) in ["silent", "speaking"].iter().zip(&mut took) {
        took.sort_unstable();
        println!("{of}: least {:?}, median {:?}", took[0], took[1000]);
    }
}

impl Bench {
    fn showing(entities: &str) -> Self {
        Self::with(entities, &[("face.glb", with_shapes(&FIVE))])
    }

    fn video(&mut self) -> Mut<'_, Video> {
        let screen = self.entity("screen");

        self.game.world.get_mut(screen).expect("a video")
    }

    fn sound_of_the_film(&self) -> Piece {
        Piece::read(&self.folder.join("voice.wav")).expect("a sound")
    }

    fn shows_at(&mut self, sound: &Piece, seconds: f64) {
        let screen = self.entity("screen");
        let video = self.video().clone();
        let clock = *self.game.world.resource::<Clock>();

        let said = said_in_a_film(
            (screen, &SoundGroups::default()),
            &video,
            ("cut.webm", sound),
            (seconds, &clock),
        );

        self.sounds.is_also_voiced_by(said.into_iter().collect());
        self.passes(A_SIXTIETH);
    }

    fn stands_in_the_film_at(&mut self, sound: &Piece, seconds: f64) -> Vec<f32> {
        for _ in 0..12 {
            self.shows_at(sound, seconds);
        }

        self.weights("guard")
    }
}

fn is_ah(weights: &[f32]) -> bool {
    weights[0] > 0.45 && weights[1] + weights[2] < 0.3
}

fn is_ee(weights: &[f32]) -> bool {
    weights[1] > 0.45 && weights[0] + weights[2] < 0.3
}

fn is_oo(weights: &[f32]) -> bool {
    weights[2] > 0.45 && weights[0] + weights[1] < 0.3
}

#[test]
fn a_film_that_names_whose_voice_it_is_moves_their_mouth_by_what_is_heard_of_it() {
    let mut bench = Bench::showing(SHOWN_ELSEWHERE);

    let sound = bench.sound_of_the_film();

    bench.video().said_by = "guard".to_owned();

    let ah = bench.stands_in_the_film_at(&sound, IN_AH);
    let ee = bench.stands_in_the_film_at(&sound, IN_EE);
    let paused = bench.stands_in_the_film_at(&sound, IN_THE_PAUSE);
    let come_round = bench.stands_in_the_film_at(&sound, IN_AH);

    assert!(is_ah(&ah), "{ah:?}");
    assert!(is_ee(&ee), "{ee:?}");
    assert!(paused.iter().all(|weight| *weight < 0.1), "{paused:?}");
    assert!(is_ah(&come_round), "{come_round:?}");
}

#[test]
fn a_paused_film_holds_the_mouth_where_it_is() {
    let mut bench = Bench::showing(SHOWN);

    let sound = bench.sound_of_the_film();

    bench.video().group = "voices".to_owned();
    bench.stands_in_the_film_at(&sound, IN_OO);
    bench.video().paused = true;

    let held = bench.stands_in_the_film_at(&sound, IN_OO);

    assert!(is_oo(&held), "{held:?}");
}

#[test]
fn a_film_that_is_a_voice_is_said_by_who_it_stands_on_and_any_other_by_nobody_and_costs_nothing() {
    let mut voice = Bench::showing(SHOWN);
    let mut picture = Bench::showing(SHOWN);
    let sound = voice.sound_of_the_film();

    voice.video().group = "voices".to_owned();

    let before = picture.sounds.bytes();
    let spoken = voice.stands_in_the_film_at(&sound, IN_AH);

    picture.stands_in_the_film_at(&sound, IN_AH);

    assert!(is_ah(&spoken), "{spoken:?}");
    assert!(!picture.says_anything("guard"));
    assert!(!picture.is_working_out_mouths());
    assert_eq!(picture.sounds.bytes(), before);
}

#[test]
fn a_film_heard_in_another_language_moves_the_mouth_by_that_voice() {
    let mut bench = Bench::showing(SHOWN);

    let roots = Roots::of(&bench.folder.join("scene.toml"), None, Path::new(""));
    let watcher = Watcher::within(roots.clone());

    let voices = Voices::within(roots, watcher.eye().0);

    fs::write(
        bench.folder.join("cut.de.wav"),
        wave(&voiced(&SAID_IN_GERMAN)),
    )
    .expect("a voice");
    fs::write(
        bench.folder.join("cut.webm"),
        b"not read where a voice is there",
    )
    .expect("a film");

    let dubbed = voices.read_for_a_film("cut.webm", 3.4, asked(Some("de")));
    let german = dubbed.sound.expect("a sound");

    bench.video().group = "voices".to_owned();

    let heard = bench.stands_in_the_film_at(&german, 0.5);

    assert!(is_oo(&heard), "{heard:?}");
    assert!(
        dubbed
            .spoken
            .is_some_and(|spoken| spoken.heard_in == Some("de"))
    );
}

#[test]
fn a_film_moves_a_mouth_no_further_while_it_or_its_world_stands_still() {
    let screen = Entity::PLACEHOLDER;
    let sound = Bench::talking();
    let piece = Piece::read_through(&sound.folder.join("voice.wav"), recorded_at).expect("a sound");

    let going = Clock::default();
    let held = Clock {
        is_paused: true,
        ..Clock::default()
    };
    let goes = |video: &Video, clock: &Clock| {
        said_in_a_film(
            (screen, &SoundGroups::default()),
            video,
            ("cut.webm", &piece),
            (0.0, clock),
        )
        .map(|said| said.goes)
    };

    let over_the_screen = Video {
        group: "voices".to_owned(),
        ..Video::default()
    };
    let paused = Video {
        paused: true,
        ..over_the_screen.clone()
    };
    let on_a_sheet = Video {
        fills_the_screen: false,
        ..over_the_screen.clone()
    };

    assert_eq!(goes(&over_the_screen, &going), Some(1.0));
    assert_eq!(goes(&paused, &going), Some(0.0));
    assert_eq!(goes(&on_a_sheet, &held), Some(0.0));
    assert_eq!(goes(&Video::default(), &going), None);
}
