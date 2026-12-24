use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use laurus_audio::Clip;
use laurus_runtime::{
    Error, FilmShot, Game, Makes, Rate, Reached, Result, Shooting, Size, Subject, Wrapped,
    shoots_a_film,
};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SEEN_AT: Size = Size {
    width: 64,
    height: 48,
};
const FRAMES_A_SECOND: usize = 48_000;
const FRAMES_OF_TWO_BLOCKS: usize = 128;
const FRAMES_OF_THREE_BLOCKS: usize = 192;
const FRAMES_OF_A_TICK_OF_A_FILM: isize = 48;
const FARTHEST_LOOKED_FOR: isize = 480;
const FLASHES_AT: f64 = 0.5;
const PICTURES: usize = 30;
const DARK: f32 = 0.02;
const AUDIBLE: f32 = 0.002;

const FLASH: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0
sun_height = 45.0

[entities.eye]
place = { at = [0.0, 1.0, 0.0] }
view = { field = 60.0, stops = 12.0 }

[entities.other]
cutscene = { plays = true, lasts = 5.0 }

[entities.flash]
name = "A flash"
cutscene = { lasts = 1.0 }

[entities.lights-up]
parent = "flash"
lane = { sets = "sky.lux", keys = "0 0 hold\n0.5 60000 hold" }

[entities.is-heard]
parent = "flash"
cue = { begins = 0.5, of = "click" }

[entities.click]
sound = { file = "click.wav", everywhere = true, plays = false }
"#;

const PLAYED: &str = r#"
laurus = "scene"
version = 1

[entities.eye]
place = { at = [0.0, 1.0, 0.0] }
view = { field = 60.0 }

[entities.playing]
cutscene = { plays = true, lasts = 1.0 }

[entities.its-film]
parent = "playing"
cue = { of = "film" }

[entities.film]
video = { file = "flash.webm", plays = false }
"#;

const ASKED: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.eye]
place = { at = [0.0, 0.0, 0.0] }
view = { field = 60.0, stops = 0.0 }

[entities.square]
place = { at = [-0.5, -0.5, 5.0] }
model = { file = "models/square.gltf" }
script = { file = "comes.rhai" }
"#;

const COMES: &str = r#"
fn begins() {
    asks("come", "KeyF");
}

fn each_step(seconds) {
    if pressed("come") {
        me.place.at = vec(-0.5, -0.5, -1.0);
    }
}
"#;

const ASKED_AT_ITS_TENTH_STEP: &str = r#"laurus = "tape"
version = 1
steps = 20
moments = [
    { at = 10, holds = { come = [1.0, 0.0] }, lets_go = ["come"] },
]
"#;

fn a_click() -> Vec<u8> {
    let samples = 4_800_u32;
    let bytes = samples * 2;
    let rate = FRAMES_A_SECOND as u32;

    [
        b"RIFF".as_slice(),
        &(36 + bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * 2).to_le_bytes(),
        &2_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &bytes.to_le_bytes(),
    ]
    .concat()
    .into_iter()
    .chain((0..samples).flat_map(|sample| {
        let is_high = sample / 24 % 2 == 0;

        (if is_high { 16_000_i16 } else { -16_000 }).to_le_bytes()
    }))
    .collect()
}

fn a_flash() -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), FLASH).expect("a scene");
    fs::write(scratch.path("click.wav"), a_click()).expect("a sound");

    scratch
}

fn asked(scratch: &Scratch, into: &str) -> Shooting {
    Shooting {
        subject: Subject::Cutscene(Some("A flash".to_owned())),
        rate: Rate::Thirty,
        size: SEEN_AT,
        frames: 4,
        grain: None,
        hdr: false,
        after: Duration::ZERO,
        lasts: None,
        lighting: None,
        into: scratch.path(into),
    }
}

fn shot(scratch: &Scratch, asked: &Shooting) -> Result<FilmShot> {
    let wrapped = shoots_a_film(
        (&gpu(), &scratch.path("scene.toml")),
        asked,
        (&scratch.folders(), &Makes::from(|| Ok(Game::default()))),
        &Arc::default(),
        &mut |_| {},
    )?;

    match wrapped {
        Wrapped::Made(shot) => Ok(shot),
        Wrapped::Stopped => panic!("nobody stopped it"),
    }
}

fn brightness(picture: &Path) -> f32 {
    let (_, pixels) = shown(picture);
    let all: f32 = pixels.iter().map(|part| f32::from(*part)).sum();

    all / pixels.len() as f32 / 255.0
}

fn pictures_in(folder: &Path) -> Vec<f32> {
    (0..)
        .map(|number| folder.join(format!("{number:06}.png")))
        .take_while(|picture| picture.exists())
        .map(|picture| brightness(&picture))
        .collect()
}

fn first_bright(pictures: &[f32]) -> usize {
    pictures
        .iter()
        .position(|picture| *picture > DARK)
        .expect("a bright picture")
}

fn heard_in(file: &Path) -> Clip {
    let extension = file.extension().and_then(|extension| extension.to_str());

    Clip::read(fs::read(file).expect("a file"), extension).expect("sound")
}

fn first_heard(clip: &Clip) -> usize {
    clip.samples()
        .chunks(clip.channels())
        .position(|frame| frame.iter().any(|sample| sample.abs() > AUDIBLE))
        .expect("a click")
}

fn moved_from(one: &Clip, other: &Clip) -> isize {
    let of_one_ear = |clip: &Clip| -> Vec<f32> {
        clip.samples()
            .iter()
            .step_by(clip.channels())
            .copied()
            .collect()
    };
    let [one, other] = [one, other].map(of_one_ear);

    let likeness = |moved: &isize| -> f32 {
        one.iter()
            .enumerate()
            .filter_map(|(frame, sample)| {
                let there = other.get(frame.checked_add_signed(*moved)?)?;

                Some(sample * there)
            })
            .sum()
    };

    (-FARTHEST_LOOKED_FOR..=FARTHEST_LOOKED_FOR)
        .max_by(|one, other| likeness(one).total_cmp(&likeness(other)))
        .expect("a place")
}

fn left_in(scratch: &Scratch) -> BTreeSet<String> {
    fs::read_dir(scratch.path(""))
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn a_cutscene_is_filmed_picture_by_picture_with_what_is_heard_beginning_where_it_is_seen() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_flash();
    let made = shot(&scratch, &asked(&scratch, "pictures")).expect("pictures");

    let pictures = pictures_in(&scratch.path("pictures"));
    let heard = heard_in(&scratch.path("pictures/sound.wav"));
    let flashes = first_bright(&pictures);
    let clicks = first_heard(&heard);

    assert_eq!((made.pictures, made.seconds), (PICTURES as u64, 1.0));
    assert_eq!(made.frames, 4 * PICTURES as u64);
    assert_eq!(pictures.len(), PICTURES);
    assert_eq!(heard.frames(), FRAMES_A_SECOND);
    assert_eq!(flashes as f64 / 30.0, FLASHES_AT);
    assert!(
        clicks.abs_diff(flashes * FRAMES_A_SECOND / 30) <= FRAMES_OF_TWO_BLOCKS,
        "heard at frame {clicks} and seen in picture {flashes}"
    );
}

#[test]
fn a_film_is_played_by_the_engine_with_its_picture_and_its_sound_in_step() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_flash();

    for into in ["flash.webm", "flash"] {
        shot(&scratch, &asked(&scratch, into)).expect("a film");
    }

    let as_mixed = heard_in(&scratch.path("flash/sound.wav"));
    let of_the_film = heard_in(&scratch.path("flash.webm"));

    let moved = moved_from(&as_mixed, &of_the_film);

    assert!(moved.abs() <= FRAMES_OF_A_TICK_OF_A_FILM, "{moved}");

    fs::write(scratch.path("scene.toml"), PLAYED).expect("a scene");

    let as_it_plays = Shooting {
        subject: Subject::Cutscene(None),
        ..asked(&scratch, "played")
    };

    shot(&scratch, &as_it_plays).expect("the film played");

    let pictures = pictures_in(&scratch.path("played"));
    let heard = heard_in(&scratch.path("played/sound.wav"));
    let flashes = first_bright(&pictures);
    let moved = moved_from(&as_mixed, &heard);

    assert_eq!(flashes, PICTURES / 2);
    assert!(moved.unsigned_abs() <= FRAMES_OF_THREE_BLOCKS, "{moved}");
}

#[test]
fn a_film_shot_twice_is_the_same_to_the_byte_and_one_begun_later_goes_on_from_there() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_flash();

    for into in ["one.webm", "other.webm"] {
        shot(&scratch, &asked(&scratch, into)).expect("a film");
    }

    let [one, other] =
        ["one.webm", "other.webm"].map(|film| fs::read(scratch.path(film)).expect("a film"));

    assert!(one == other);

    let later = Shooting {
        after: Duration::from_millis(400),
        lasts: Some(Duration::from_millis(200)),
        ..asked(&scratch, "later")
    };

    let made = shot(&scratch, &later).expect("a part of it");
    let clicks = first_heard(&heard_in(&scratch.path("later/sound.wav")));

    assert_eq!(made.pictures, 6);
    assert_eq!(first_bright(&pictures_in(&scratch.path("later"))), 3);
    assert!(clicks.abs_diff(FRAMES_A_SECOND / 10) <= FRAMES_OF_TWO_BLOCKS);
}

#[test]
fn a_tape_is_filmed_as_it_was_played() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), ASKED).expect("a scene");
    fs::write(scratch.path("comes.rhai"), COMES).expect("a script");
    fs::write(scratch.path("asked.tape"), ASKED_AT_ITS_TENTH_STEP).expect("a tape");

    let taped = Shooting {
        subject: Subject::Tape(scratch.path("asked.tape")),
        rate: Rate::Sixty,
        ..asked(&scratch, "taped")
    };

    shot(&scratch, &taped).expect("a tape filmed");

    let pictures = pictures_in(&scratch.path("taped"));

    assert_eq!(pictures.len(), 20);
    assert_eq!(first_bright(&pictures), 11);
}

#[test]
fn a_film_that_is_stopped_leaves_nothing_of_itself() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_flash();
    let before = left_in(&scratch);
    let gpu = gpu();

    for into in ["stopped.webm", "stopped"] {
        let stops = Arc::new(AtomicBool::new(false));
        let mut seen_meanwhile = BTreeSet::new();
        let mut last = None;

        let wrapped = shoots_a_film(
            (&gpu, &scratch.path("scene.toml")),
            &asked(&scratch, into),
            (&scratch.folders(), &Makes::from(|| Ok(Game::default()))),
            &stops,
            &mut |reached: Reached| {
                last = Some(reached);

                if reached.pictures == 10 {
                    seen_meanwhile = left_in(&scratch);
                    stops.store(true, Ordering::Relaxed);
                }
            },
        )
        .expect("it stops as asked");

        let mut left = left_in(&scratch);

        left.remove("library");

        assert_eq!(wrapped, Wrapped::Stopped);
        assert_eq!(
            last,
            Some(Reached {
                pictures: 10,
                of: PICTURES as u64
            })
        );
        assert!(seen_meanwhile.iter().any(|name| name.starts_with(into)));
        assert!(!seen_meanwhile.contains(into));
        assert_eq!(left, before);
    }
}

#[test]
fn what_cannot_be_filmed_is_refused_before_anything_is_drawn() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_flash();
    let flash = asked(&scratch, "flash.webm");

    fs::create_dir_all(scratch.path("kept")).expect("a folder");
    fs::write(scratch.path("kept/a.txt"), "kept").expect("a file");

    let refused = |asked: Shooting| shot(&scratch, &asked).expect_err("it is refused");

    let of_nothing = refused(Shooting {
        subject: Subject::Cutscene(Some("nobody".to_owned())),
        ..flash.clone()
    });
    let of_an_odd_size = refused(Shooting {
        size: Size {
            width: 63,
            height: 48,
        },
        ..flash.clone()
    });
    let after_its_end = refused(Shooting {
        after: Duration::from_secs(1),
        ..flash.clone()
    });
    let into_a_full_folder = refused(asked(&scratch, "kept"));
    let into_no_film = refused(asked(&scratch, "flash.mp4"));

    assert!(matches!(of_nothing, Error::NoSuchCutscene { name } if name == "nobody"));
    assert!(matches!(
        of_an_odd_size,
        Error::WritingAFilm {
            source: laurus_video::Error::NoSizeOfAFilm {
                width: 63,
                height: 48
            }
        }
    ));
    assert!(matches!(after_its_end, Error::NothingLeftToFilm { .. }));
    assert!(matches!(into_a_full_folder, Error::AlreadyThere { .. }));
    assert!(matches!(into_no_film, Error::NoFilmByItsName { .. }));
    assert!(!scratch.path("flash.webm").exists());
}
