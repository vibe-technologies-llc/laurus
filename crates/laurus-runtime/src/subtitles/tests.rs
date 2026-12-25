use std::{
    cell::RefCell,
    collections::HashSet,
    env, fs,
    iter::repeat_n,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use glam::{DVec3, Vec3};
use laurus_audio::{Desk, Ears, Mixer, desk_and_mixer};
use laurus_core::Reading;
use laurus_interface::{Around, Rect, Shows, Speech};
use laurus_scene::{Id, Known, Place, Scene, Written};

use super::{
    Asked, Captions, Heard, HeardFrom, Speaking, Subtitled, TypedWith, WaitNoted, names_beside,
};
use crate::{
    cutscenes::{SKIPPING_WAITS_FOR_YOU, Voices},
    game::Game,
    roots::Roots,
    sound::{Sound, Sounds},
    speech::engine::in_english,
    voices::tests::{Folder, RATE as VOICES_RATE, a_tone, a_wave_of, asked},
    watch::{Eye, Watcher},
};

const RATE: u32 = 8000;
const SECONDS_OF_THE_VOICE: f64 = 0.5;
const A_TWENTIETH: Duration = Duration::from_millis(50);
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const A_FONT: &[u8] = include_bytes!("../../../laurus-interface/src/fuzzed/few-signs.ttf");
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
        heard_in: None,
        spoken: None,
        begins_after: 0.0,
    }
}

fn in_two_halves(first: &str, second: &str, seconds: f64) -> Vec<u8> {
    let [half, whole] = [seconds * 0.5, seconds].map(|at| format!("00:{at:06.3}"));

    format!("WEBVTT\n\n00:00.000 --> {half}\n{first}\n\n{half} --> {whole}\n{second}\n")
        .into_bytes()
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
            .map(|beside| beside.at(&spoken_by("voice.ogg", 0.5))[0].plain())
    };
    let found = |file: &str| {
        let heard = Heard {
            file: file.to_owned(),
            language: None,
        };

        Subtitled::found_beside(&scratch.roots(), &heard, &Eye::default())
    };

    let intro = found("intro.webm");
    let outro = found("outro.ogg");
    let none = found("nothing.ogg");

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
    let mut captions = Captions::within(roots, &watcher);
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
        sounds.hear(&mut game.world, None, (&EARS, 1.0), &[], A_TWENTIETH);

        let speaking = sounds.speaking(&game.world);

        captions.wait_for_all_of(&speaking);
        captions.follow((&speaking, &[]), EARS.at, SAID, (&Speech::default(), ""));

        let seconds = speaking.first().map(|one| one.seconds);

        heard.push((
            seconds,
            captions
                .said()
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        ));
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
fn subtitles_are_those_of_the_words_and_keep_pace_with_the_voice_that_is_heard() {
    let folder = Folder::holding([
        ("line.wav", a_tone(1.0, 220.0)),
        ("line.de.wav", a_tone(2.0, 440.0)),
        ("line.fr.wav", a_tone(0.5, 880.0)),
        ("line.vtt", in_two_halves("one", "two", 1.0)),
        ("line.de.vtt", in_two_halves("eins", "zwei", 2.0)),
        ("line.de.fr.vtt", in_two_halves("un", "deux", 1.0)),
    ]);
    let roots = folder.roots();

    let said_at = |voice: &'static str, words: &'static str, share: f64| {
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots.clone(), &watcher);
        let mut captions = Captions::within(roots.clone(), &watcher);

        sounds.is_heard_in(asked(Some(voice)));
        sounds.bring(&HashSet::from(["line.wav".to_owned()]));

        let spoken = sounds.spoken("line.wav").cloned();
        let lasts = spoken
            .as_ref()
            .map_or(1.0, |spoken| spoken.lasts_in(spoken.heard_in));

        let speaking = [Speaking {
            heard_in: sounds.heard_in_of("line.wav"),
            spoken,
            ..spoken_by("line.wav", share * lasts)
        }];
        let asked = Asked {
            language: Some(words),
            ..SAID
        };

        captions.wait_for_all_of(&speaking);
        captions.follow((&speaking, &[]), EARS.at, asked, (&Speech::default(), ""));

        captions.said().join(" ")
    };

    for (voice, words, first, second) in [
        ("en", "en", "one", "two"),
        ("de", "de", "eins", "zwei"),
        ("de", "en", "one", "two"),
        ("en", "de", "eins", "zwei"),
        ("fr", "de", "eins", "zwei"),
    ] {
        assert_eq!(said_at(voice, words, 0.4), first, "{voice} {words}");
        assert_eq!(said_at(voice, words, 0.6), second, "{voice} {words}");
    }

    assert_eq!(said_at("de", "fr", 0.2), "un");
    assert_eq!(said_at("de", "fr", 0.4), "deux");
    assert_eq!(said_at("en", "fr", 0.4), "one");
}

#[test]
fn subtitles_go_with_a_sound_whose_beginning_was_cut() {
    let quiet_then = |quiet: f64, loud: f64| {
        let frames = |seconds: f64| (seconds * f64::from(VOICES_RATE)) as usize;

        a_wave_of(
            repeat_n(0.0, frames(quiet))
                .chain([0.5_f32, -0.5].into_iter().cycle().take(frames(loud))),
        )
    };
    let folder = Folder::holding([
        ("line.wav", quiet_then(1.0, 1.0)),
        ("line.de.wav", quiet_then(2.0, 2.0)),
        ("alone.wav", quiet_then(1.0, 1.0)),
        ("line.en.vtt", in_two_halves("quiet", "loud", 2.0)),
        ("line.de.vtt", in_two_halves("still", "laut", 4.0)),
        ("alone.vtt", in_two_halves("quiet", "loud", 2.0)),
        (
            "brought.toml",
            b"laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"*.wav\"\nsilence_under = -60\n"
                .to_vec(),
        ),
    ]);
    let roots = folder.roots();

    let said_at = |file: &str, voice: &'static str, words: &'static str, seconds: f64| {
        let watcher = Watcher::within(roots.clone());
        let mut sounds = Sounds::within(roots.clone(), &watcher).kept_in(folder.0.join("library"));
        let mut captions = Captions::within(roots.clone(), &watcher);

        sounds.is_heard_in(asked(Some(voice)));
        sounds.bring(&HashSet::from([file.to_owned()]));

        let speaking = [Speaking {
            heard_in: sounds.heard_in_of(file),
            spoken: sounds.spoken(file).cloned(),
            begins_after: sounds.begins_after(file),
            ..spoken_by(file, seconds)
        }];
        let asked = Asked {
            language: Some(words),
            ..SAID
        };

        captions.wait_for_all_of(&speaking);
        captions.follow((&speaking, &[]), EARS.at, asked, (&Speech::default(), ""));

        (captions.said().join(" "), sounds.lasts_of(file))
    };

    let (says, lasts) = said_at("alone.wav", "en", "en", 0.1);

    assert_eq!(says, "loud");
    assert!((lasts.expect("a length") - 1.005).abs() < 1e-3);
    assert_eq!(said_at("line.wav", "en", "en", 0.1).0, "loud");
    assert_eq!(said_at("line.wav", "de", "de", 0.1).0, "laut");
    assert_eq!(said_at("line.wav", "de", "en", 0.1).0, "loud");
}

#[test]
fn what_is_too_far_away_to_be_heard_well_is_not_subtitled_and_what_is_everywhere_is() {
    let scratch = Scratch::new("far");

    scratch.holds("voice.vtt", VOICE);

    let mut captions = Captions::within(scratch.roots(), &Watcher::default());

    let at = |metres: f64| Speaking {
        heard: HeardFrom::At {
            at: DVec3::new(0.0, 0.0, -metres),
            decibels: 0.0,
            falls: None,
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
            (&Speech::default(), ""),
        );

        assert_eq!(!captions.said().is_empty(), is_said, "{speaking:?}");
    }

    captions.follow(
        (&[spoken_by("voice.wav", 0.1)], &[]),
        DVec3::ZERO,
        Asked { on: false, ..SAID },
        (&Speech::default(), ""),
    );

    assert!(captions.said().is_empty());
}

#[test]
fn subtitles_stand_at_the_bottom_in_the_middle_and_grow_as_they_are_asked_to() {
    let scratch = Scratch::new("laid");

    scratch.holds("voice.vtt", VOICE);

    let mut captions = Captions::within(scratch.roots(), &Watcher::default());
    let speaking = [spoken_by("voice.wav", 0.1)];

    captions.wait_for_all_of(&speaking);

    let mut laid = |larger: f32| {
        captions.follow(
            (&speaking, &[]),
            DVec3::ZERO,
            Asked { larger, ..SAID },
            (&Speech::default(), ""),
        );
        captions
            .shows(SCREEN, None, &ink, &|_, _| {})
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

#[test]
fn a_wait_to_skip_stands_at_the_top_right_and_is_told_aloud_naming_its_key() {
    let scratch = Scratch::new("noted");

    let mut captions = Captions::within(scratch.roots(), &Watcher::default());
    let waits_for_one_of = |of: u8| WaitNoted {
        says: SKIPPING_WAITS_FOR_YOU,
        voices: Voices { asked: 1, of },
        keys: vec![Shows {
            letters: "↵".to_owned(),
            around: Around::Cap,
            called: "Enter".to_owned(),
        }],
    };
    let mut told = |noted: Option<WaitNoted>| {
        let mut reading = Reading::default();

        captions.follow((&[], &[]), DVec3::ZERO, SAID, (in_english(), ""));
        captions.notes(noted);

        let is_drawn = captions.shows(SCREEN, None, &ink, &|_, _| {}).is_some();

        captions.is_told_with(&mut reading);

        assert_eq!(reading.tops.len(), reading.parts.len());
        assert_eq!(is_drawn, !reading.parts.is_empty());

        reading.parts.pop()
    };

    assert_eq!(told(None), None);

    let first = told(Some(waits_for_one_of(3))).expect("it is told");

    assert_eq!(first.name, "1 of 3 want to skip   Enter");
    assert!(first.speaks_up);
    assert!(first.at[1] < SCREEN[1] as f32 * 0.1, "{first:?}");
    assert!(first.at[0] > SCREEN[0] as f32 * 0.6, "{first:?}");
    assert!(first.at[0] + first.size[0] < SCREEN[0] as f32, "{first:?}");

    let as_one_left = told(Some(waits_for_one_of(2))).expect("it is told");

    assert_eq!(as_one_left.name, "1 of 2 want to skip   Enter");
    assert_eq!(told(None), None);
}

#[test]
fn words_of_a_cue_that_lean_are_heavy_or_underlined_are_written_so_and_those_said_alike_once() {
    let scratch = Scratch::new("emphasised");

    scratch.holds(
        "voice.vtt",
        "WEBVTT\n\n00:00.000 --> 00:01.000\nno <i>never</i> <b><u>go</u></b>\n\n00:00.000 --> 00:01.000\nno never go\n",
    );
    scratch.holds(
        "plain.vtt",
        "WEBVTT\n\n00:00.000 --> 00:01.000\nno never go\n",
    );

    let mut captions = Captions::within(scratch.roots(), &Watcher::default());

    let mut drawn = |file: &str| {
        let speaking = [spoken_by(file, 0.1)];

        captions.wait_for_all_of(&speaking);
        captions.follow(
            (&speaking, &[]),
            DVec3::ZERO,
            SAID,
            (&Speech::default(), ""),
        );

        assert_eq!(captions.said(), ["no never go"]);

        captions
            .shows(SCREEN, None, &ink, &|_, _| {})
            .expect("words are shown")
            .drawn()
            .clone()
    };

    let emphasised = drawn("voice.wav");
    let plain = drawn("plain.wav");
    let corners_of_a_line = 4;

    assert_eq!(
        emphasised.corners.len(),
        plain.corners.len() + corners_of_a_line
    );
    assert_ne!(
        emphasised.corners.last().map(|corner| corner.within),
        plain.corners.last().map(|corner| corner.within)
    );
}

#[test]
fn subtitles_written_again_or_beside_what_speaks_again_are_read_again() {
    const WRITTEN_WITHIN: Duration = Duration::from_secs(20);

    let scratch = Scratch::new("again");
    let watcher = Watcher::within(scratch.roots());
    let speaking = [spoken_by("voice.wav", 0.1)];
    let says = |words: &str| format!("WEBVTT\n\n00:00.000 --> 00:01.000\n{words}\n");

    let mut captions = Captions::within(scratch.roots(), &watcher);

    let mut follows = |speaking: &[Speaking], meant: &[&str]| {
        let began = Instant::now();

        while began.elapsed() < WRITTEN_WITHIN {
            captions.follow((speaking, &[]), DVec3::ZERO, SAID, (&Speech::default(), ""));

            if captions.said() == meant {
                return true;
            }

            thread::sleep(A_TWENTIETH);
        }

        false
    };

    scratch.holds("voice.vtt", says("as first written"));

    assert!(follows(&speaking, &["as first written"]));

    scratch.holds("voice.vtt", says("written again, and longer"));

    assert!(follows(&speaking, &["written again, and longer"]));

    scratch.holds("voice.vtt", "no longer what it was");

    assert!(follows(&speaking, &[]));

    scratch.holds("voice.vtt", says("mended"));

    assert!(follows(&speaking, &["mended"]));

    scratch.holds("other.vtt", says("beside another"));
    fs::remove_file(scratch.0.join("voice.vtt")).expect("a file taken away");

    assert!(follows(&speaking, &[]));

    scratch.holds("voice.vtt", says("back beside it"));

    assert!(follows(&[], &[]));
    assert!(follows(&speaking, &["back beside it"]));
}

#[test]
fn subtitles_stand_above_the_keyboard_and_above_the_words_typed_with_it() {
    let scratch = Scratch::new("lifted");

    scratch.holds("voice.vtt", VOICE);

    let mut captions = Captions::within(scratch.roots(), &Watcher::default());
    let speaking = [spoken_by("voice.wav", 0.1)];

    captions.wait_for_all_of(&speaking);
    captions.follow(
        (&speaking, &[]),
        DVec3::ZERO,
        SAID,
        (&Speech::default(), ""),
    );

    let mut foot_with = |typed: Option<TypedWith>| {
        captions
            .shows(SCREEN, typed, &ink, &|_, _| {})
            .expect("words are shown");

        let (_, rect) = captions.laid_in().remove(0);

        rect.at[1] + rect.size[1]
    };
    let field = |top: f32| {
        Some(Rect {
            at: [400.0, top],
            size: [1100.0, 60.0],
        })
    };
    let typed = |into: Option<Rect>| {
        Some(TypedWith {
            room_below: 400.0,
            into,
        })
    };

    let alone = foot_with(None);

    assert_eq!(foot_with(typed(None)), 1080.0 - 400.0 - 16.0);
    assert_eq!(foot_with(typed(field(100.0))), 1080.0 - 400.0 - 16.0);
    assert_eq!(foot_with(typed(field(600.0))), 600.0 - 16.0);
    assert_eq!(foot_with(None), alone);
}

#[test]
fn subtitles_are_written_in_the_font_a_project_names_for_them() {
    let scratch = Scratch::new("font");

    scratch.holds("voice.vtt", "WEBVTT\n\n00:00.000 --> 00:01.000\nAVA AV\n");

    let mut captions = Captions::within(scratch.roots(), &Watcher::default());
    let speaking = [spoken_by("voice.wav", 0.1)];

    captions.wait_for_all_of(&speaking);

    let mut brought_in = |font: &str| {
        let brought = RefCell::new(Vec::new());

        captions.follow(
            (&speaking, &[]),
            DVec3::ZERO,
            SAID,
            (&Speech::default(), font),
        );
        captions
            .shows(SCREEN, None, &ink, &|file, interface| {
                brought.borrow_mut().push(file.to_owned());
                interface.give_font(file, A_FONT.to_vec());
            })
            .expect("words are shown");

        (brought.into_inner(), captions.laid_in()[0].1.size)
    };

    let (nothing, of_the_engine) = brought_in("");
    let (film, of_the_film) = brought_in("fonts/film.ttf");
    let (no_more, still) = brought_in("fonts/film.ttf");

    assert!(nothing.is_empty() && no_more.is_empty());
    assert_eq!(film, ["fonts/film.ttf"]);
    assert_ne!(of_the_film, of_the_engine);
    assert_eq!(still, of_the_film);
    assert_eq!(brought_in("").1, of_the_engine);
}

const A_VOICE_ON_A_SEA: &str = r#"
laurus = "scene"
version = 1

[entities.sea]
place = {}
water = { wide = 200.0, long = 200.0, ripples = 0.0 }

[entities.voice]
place.at = [0.0, 1.0, -3.0]
sound = { file = "voice.wav", loops = true }
"#;

const A_VOICE_BY_A_POND: &str = r#"
laurus = "scene"
version = 1

[flat]

[entities.pond]
place.at = [0.0, -2.0, 0.0]
solid = { size = [20.0, 4.0, 1.0], lets_through = true }
fluid = {}

[entities.voice]
place.at = [-3.0, 1.0, 0.0]
sound = { file = "voice.wav", loops = true }
"#;

const ALL_THE_WHILE: &str = "WEBVTT\n\n00:00.000 --> 00:30.000\nHello there\n";

struct Listening {
    game: Game,
    sounds: Sounds,
    captions: Captions,
    desk: Desk,
    _mixer: Mixer,
    _folder: Folder,
}

impl Listening {
    fn to(scene: &str) -> Self {
        let folder = Folder::holding([
            ("voice.wav", a_tone(2.0, 220.0)),
            ("voice.vtt", ALL_THE_WHILE.as_bytes().to_vec()),
        ]);
        let roots = folder.roots();
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots.clone(), &watcher);
        let captions = Captions::within(roots, &watcher);
        let mut game = Game::default();
        let (desk, _mixer) = desk_and_mixer();

        sounds.bring(&HashSet::from(["voice.wav".to_owned()]));
        game.begin(&Scene::read(scene, game.registry()).expect("a scene"))
            .expect("it begins");

        Self {
            game,
            sounds,
            captions,
            desk,
            _mixer,
            _folder: folder,
        }
    }

    fn is_said_to(&mut self, ears_up: f64, with_a_desk: bool) -> bool {
        let ears = Ears {
            at: DVec3::new(0.0, ears_up, 0.0),
            ..EARS
        };

        self.game.advance(A_TWENTIETH);
        self.sounds.hear(
            &mut self.game.world,
            with_a_desk.then_some(&mut self.desk),
            (&ears, 1.0),
            &[],
            A_TWENTIETH,
        );

        let speaking = self.sounds.speaking(&self.game.world);

        self.captions.wait_for_all_of(&speaking);
        self.captions
            .follow((&speaking, &[]), ears.at, SAID, (&Speech::default(), ""));

        !self.captions.said().is_empty()
    }

    fn said_over(&mut self, frames: usize, ears_up: f64) -> Vec<bool> {
        (0..frames)
            .map(|_| self.is_said_to(ears_up, true))
            .collect()
    }
}

#[test]
fn a_line_on_the_bank_goes_from_who_dived_and_comes_back_with_them_without_flicker() {
    for scene in [A_VOICE_ON_A_SEA, A_VOICE_BY_A_POND] {
        let mut listening = Listening::to(scene);

        assert!(listening.said_over(10, 1.0).iter().all(|said| *said));

        for _ in 0..4 {
            assert!(
                listening.said_over(10, -1.0).iter().all(|said| *said),
                "{scene}"
            );
            assert!(
                listening.said_over(4, 1.0).iter().all(|said| *said),
                "{scene}"
            );
        }

        let dived = listening.said_over(40, -1.0);
        let goes_after = dived.iter().position(|said| !said).expect("it goes");

        assert!((15..=21).contains(&goes_after), "{goes_after} {scene}");
        assert!(dived[goes_after..].iter().all(|said| !said), "{dived:?}");
        assert!(
            listening.said_over(10, 1.0).iter().all(|said| *said),
            "{scene}"
        );
    }
}

#[test]
fn a_line_under_water_is_captioned_to_who_is_under_with_it() {
    let below = A_VOICE_ON_A_SEA.replace("[0.0, 1.0, -3.0]", "[0.0, -2.0, -3.0]");
    let mut listening = Listening::to(&below);

    assert!(!listening.said_over(30, 1.0).contains(&true));
    assert!(listening.said_over(40, -1.0).iter().all(|said| *said));
}

#[test]
fn with_no_output_device_a_line_on_the_bank_is_captioned_to_who_dived() {
    let mut listening = Listening::to(A_VOICE_ON_A_SEA);

    for _ in 0..40 {
        assert!(listening.is_said_to(-1.0, false));
    }
}
