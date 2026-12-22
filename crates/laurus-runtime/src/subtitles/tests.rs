use std::{
    collections::HashSet,
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use glam::{DVec3, Vec3};
use laurus_audio::Ears;
use laurus_interface::Speech;
use laurus_scene::{Id, Known, Place, Scene, Written};

use super::{Asked, Captions, HeardFrom, Speaking, Subtitled, names_beside};
use crate::{
    game::Game,
    roots::Roots,
    sound::{Sound, Sounds},
    watch::Watcher,
};

const RATE: u32 = 8000;
const SECONDS_OF_THE_VOICE: f64 = 0.5;
const A_TWENTIETH: Duration = Duration::from_millis(50);
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const SCREEN: [u32; 2] = [1920, 1080];
const SAID: Asked = Asked {
    on: true,
    larger: 1.0,
    language: None,
};
const VOICE: &str =
    "WEBVTT\n\n00:00.000 --> 00:00.180\nHello there\n\n00:00.230 --> 00:00.430\n<i>Goodbye</i>\n";

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-subtitles-{named}-{}-{}",
            process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a folder");

        Self(folder)
    }

    fn holds(&self, file: &str, text: impl AsRef<[u8]>) {
        fs::write(self.0.join(file), text).expect("a file");
    }

    fn roots(&self) -> Roots {
        Roots::of(&self.0.join("scene.toml"), None, &self.0)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn a_wave() -> Vec<u8> {
    let frames = (f64::from(RATE) * SECONDS_OF_THE_VOICE) as u32;
    let samples: Vec<u8> = (0..frames)
        .map(|frame| ((frame as f32 * 0.3).sin() * 8000.0) as i16)
        .flat_map(i16::to_le_bytes)
        .collect();
    let mut wave = Vec::new();

    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16_u32.to_le_bytes());
    wave.extend_from_slice(&1_u16.to_le_bytes());
    wave.extend_from_slice(&1_u16.to_le_bytes());
    wave.extend_from_slice(&RATE.to_le_bytes());
    wave.extend_from_slice(&(RATE * 2).to_le_bytes());
    wave.extend_from_slice(&2_u16.to_le_bytes());
    wave.extend_from_slice(&16_u16.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    wave.extend_from_slice(&samples);

    wave
}

fn spoken_by(file: &str, seconds: f64) -> Speaking {
    Speaking {
        file: file.to_owned(),
        seconds,
        heard: HeardFrom::Everywhere,
    }
}

fn ink(colour: [f32; 3], opacity: f32) -> [f32; 4] {
    [colour[0], colour[1], colour[2], opacity]
}

#[test]
fn subtitles_are_found_beside_their_file_and_said_in_the_language_asked_for() {
    let scratch = Scratch::new("found");

    scratch.holds("intro.vtt", "WEBVTT\n\n00:00.000 --> 00:01.000\nas made\n");
    scratch.holds(
        "intro.fr.vtt",
        "WEBVTT\n\n00:00.000 --> 00:01.000\nen français\n",
    );
    scratch.holds("intro.de.vtt", "not subtitles at all");
    scratch.holds("outro.ja.vtt", "WEBVTT\n\n00:00.000 --> 00:01.000\nja\n");
    scratch.holds("outro.ko.vtt", "WEBVTT\n\n00:00.000 --> 00:01.000\nko\n");

    let said = |subtitled: &Subtitled, language: Option<&str>| {
        subtitled
            .in_language(language)
            .map(|subtitles| subtitles.at(0.5)[0].plain())
    };

    let intro = Subtitled::found_beside(&scratch.roots(), "intro.webm");
    let outro = Subtitled::found_beside(&scratch.roots(), "outro.ogg");
    let none = Subtitled::found_beside(&scratch.roots(), "nothing.ogg");

    assert_eq!(said(&intro, Some("fr")).as_deref(), Some("en français"));
    assert_eq!(said(&intro, Some("de")).as_deref(), Some("as made"));
    assert_eq!(said(&intro, None).as_deref(), Some("as made"));
    assert_eq!(said(&outro, Some("ko")).as_deref(), Some("ko"));
    assert_eq!(said(&outro, Some("en")).as_deref(), Some("ja"));
    assert_eq!(said(&none, Some("en")), None);
}

#[test]
fn the_names_looked_for_are_beside_the_file_and_in_its_folder() {
    let names: HashSet<String> = names_beside("cut/scenes/intro.webm")
        .map(|(_, name)| name)
        .collect();

    assert!(names.contains("cut/scenes/intro.vtt"));
    assert!(names.contains("cut/scenes/intro.en.vtt"));
    assert!(names.contains("cut/scenes/intro.zh.vtt"));
    assert!(
        names
            .iter()
            .all(|name| name.starts_with("cut/scenes/intro."))
    );
}

#[test]
fn a_sound_s_subtitles_follow_the_sound_and_none_are_said_once_it_is_over() {
    let scratch = Scratch::new("voice");

    scratch.holds("voice.wav", a_wave());
    scratch.holds("voice.en.vtt", VOICE);

    let roots = scratch.roots();
    let watcher = Watcher::within(roots.clone());

    let mut sounds = Sounds::within(roots.clone(), &watcher);
    let mut captions = Captions::within(roots);
    let mut game = Game::default();

    sounds.bring(&HashSet::from(["voice.wav".to_owned()]));
    game.begin(&Scene {
        entities: [(
            Id::new("voice").expect("an id"),
            Written::default()
                .with(&Place {
                    at: [0.0, 0.0, -2.0],
                    ..Place::default()
                })
                .with(&Sound {
                    file: "voice.wav".to_owned(),
                    ..Sound::default()
                }),
        )]
        .into(),
        ..Scene::default()
    })
    .expect("a scene");

    let mut heard = Vec::new();

    for _ in 0..14 {
        game.advance(A_TWENTIETH);
        sounds.hear(&mut game.world, None, EARS, A_TWENTIETH, 1.0);

        let speaking = sounds.speaking(&game.world);

        captions.wait_for_all_of(&speaking);
        captions.follow((&speaking, &[]), EARS.at, SAID, &Speech::default());

        let seconds = speaking.first().map(|one| one.seconds);

        heard.push((seconds, captions.said().to_vec()));
    }

    let entity = game
        .world
        .resource::<Known>()
        .entity(&Id::new("voice").expect("an id"))
        .expect("the voice");

    assert!(!game.world.get::<Sound>(entity).expect("a sound").plays);

    for (seconds, said) in &heard {
        let meant: &[&str] = match seconds {
            Some(at) if *at < 0.18 => &["Hello there"],
            Some(at) if (0.23..0.43).contains(at) => &["Goodbye"],
            _ => &[],
        };

        assert_eq!(said, meant, "{seconds:?} {heard:?}");
    }

    assert!(heard.iter().any(|(_, said)| said == &["Hello there"]));
    assert!(heard.iter().any(|(_, said)| said == &["Goodbye"]));
    assert_eq!(heard.last().map(|(_, said)| said.len()), Some(0));
}

#[test]
fn what_is_too_far_away_to_be_heard_well_is_not_subtitled_and_what_is_everywhere_is() {
    let scratch = Scratch::new("far");

    scratch.holds("voice.vtt", VOICE);

    let mut captions = Captions::within(scratch.roots());

    let at = |metres: f64| Speaking {
        heard: HeardFrom::At {
            at: DVec3::new(0.0, 0.0, -metres),
            decibels: 0.0,
        },
        ..spoken_by("voice.wav", 0.1)
    };

    captions.wait_for_all_of(&[at(1.0)]);

    for (speaking, is_said) in [
        (at(3.0), true),
        (at(9.0), true),
        (at(40.0), false),
        (spoken_by("voice.wav", 0.1), true),
    ] {
        captions.follow(
            (std::slice::from_ref(&speaking), &[]),
            DVec3::ZERO,
            SAID,
            &Speech::default(),
        );

        assert_eq!(!captions.said().is_empty(), is_said, "{speaking:?}");
    }

    captions.follow(
        (&[spoken_by("voice.wav", 0.1)], &[]),
        DVec3::ZERO,
        Asked { on: false, ..SAID },
        &Speech::default(),
    );

    assert!(captions.said().is_empty());
}

#[test]
fn subtitles_stand_at_the_bottom_in_the_middle_and_grow_as_they_are_asked_to() {
    let scratch = Scratch::new("laid");

    scratch.holds("voice.vtt", VOICE);

    let mut captions = Captions::within(scratch.roots());
    let speaking = [spoken_by("voice.wav", 0.1)];

    captions.wait_for_all_of(&speaking);

    let mut laid = |larger: f32| {
        captions.follow(
            (&speaking, &[]),
            DVec3::ZERO,
            Asked { larger, ..SAID },
            &Speech::default(),
        );
        captions
            .shows(SCREEN, &ink, &|_, _| {})
            .expect("words are shown");

        let laid = captions.laid_in();
        let [(said, rect)] = laid.as_slice() else {
            panic!("one line is shown")
        };

        assert_eq!(said, "Hello there");

        *rect
    };

    let made = laid(1.0);
    let larger = laid(2.0);

    let [middle, _] = made.middle();

    assert!((middle - SCREEN[0] as f32 / 2.0).abs() < 1.0, "{made:?}");
    assert!(made.at[1] > SCREEN[1] as f32 * 0.8, "{made:?}");
    assert!(made.at[1] + made.size[1] < SCREEN[1] as f32, "{made:?}");
    assert!(larger.size[0] > 1.8 * made.size[0], "{made:?} {larger:?}");
    assert!(larger.size[1] > 1.5 * made.size[1], "{made:?} {larger:?}");
    assert!(
        larger.at[1] + larger.size[1] < SCREEN[1] as f32,
        "{larger:?}"
    );
}
