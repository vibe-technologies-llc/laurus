use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};

use bevy_ecs::entity::Entity;
use laurus_asset::{Pack, Packing, files};
use laurus_scene::Name;
use laurus_script::{Faults, Script, Scripts};

use super::{
    AlsoHeardIn, Dubbed, HeardIn, Voices, VoicesOfTheGame, VoicesWished, Voicing, beside_each,
    languages_within, told_in,
};
use crate::{
    game::{Game, STEP},
    roots::Roots,
    sound::Sounds,
    watch::{Eye, Watcher},
};

pub const RATE: u32 = 48_000;
const LINES: usize = 5_000;
const FOLDERS_OF_LINES: usize = 50;

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

pub struct Folder(pub PathBuf);

pub fn a_tone(seconds: f64, hertz: f64) -> Vec<u8> {
    let frames = (f64::from(RATE) * seconds).round() as u32;

    a_wave_of((0..frames).map(|frame| {
        let turns = f64::from(frame) * hertz / f64::from(RATE);

        (turns * std::f64::consts::TAU).sin() as f32 * 0.5
    }))
}

pub fn a_wave_of(samples: impl Iterator<Item = f32>) -> Vec<u8> {
    let samples: Vec<u8> = samples
        .map(|sample| (sample * f32::from(i16::MAX)) as i16)
        .flat_map(i16::to_le_bytes)
        .collect();
    let bytes = samples.len() as u32;

    [
        b"RIFF".as_slice(),
        &(36 + bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &RATE.to_le_bytes(),
        &(RATE * 2).to_le_bytes(),
        &2_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &bytes.to_le_bytes(),
        &samples,
    ]
    .concat()
}

pub fn hertz(block: &[f32]) -> f64 {
    let crossings = block
        .windows(2)
        .filter(|two| (two[0] < 0.0) != (two[1] < 0.0))
        .count();

    crossings as f64 / 2.0 / (block.len() as f64 / f64::from(RATE))
}

impl Folder {
    pub fn holding<'a>(files: impl IntoIterator<Item = (&'a str, Vec<u8>)>) -> Self {
        let folder = Self(env::temp_dir().join(format!(
            "laurus-voices-{}-{}",
            process::id(),
            FOLDERS.fetch_add(1, Ordering::Relaxed)
        )));

        fs::create_dir_all(&folder.0).expect("a folder");

        for (file, bytes) in files {
            folder.holds(file, bytes);
        }

        folder
    }

    pub fn holds(&self, file: &str, bytes: impl AsRef<[u8]>) {
        let path = self.0.join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, bytes).expect("a file");
    }

    pub fn roots(&self) -> Roots {
        Roots::of(&self.0.join("scene.toml"), None, &self.0.join("sources"))
    }

    fn voices(&self) -> Voices {
        Voices::within(self.roots(), Eye::default())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

pub const fn asked(asked: Option<&'static str>) -> HeardIn {
    HeardIn {
        asked,
        made_in: Some("en"),
    }
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_voice_of_a_language_is_named_as_its_subtitles_are() {
    assert_eq!(told_in("line.de.ogg"), Some(("line", "de")));
    assert_eq!(told_in("line.two.de.OPUS"), Some(("line.two", "de")));

    for other in [
        "line.ogg",
        "line.klingon.ogg",
        "line.de.vtt",
        "line.de.png",
        ".de.ogg",
        "de.ogg",
    ] {
        assert_eq!(told_in(other), None, "{other}");
    }
}

#[test]
fn voices_are_found_beside_the_file_a_scene_names_in_whichever_form_they_are() {
    let folder = Folder::holding([
        ("sounds/line.ogg", vec![]),
        ("sounds/line.de.wav", vec![]),
        ("sounds/line.de.ogg", vec![]),
        ("sounds/line.fr.flac", vec![]),
        ("sounds/line.fr.vtt", vec![]),
        ("sounds/other.it.ogg", vec![]),
        ("line.ja.ogg", vec![]),
        ("sources/sounds/line.ko.ogg", vec![]),
        ("root.ogg", vec![]),
        ("root.es.ogg", vec![]),
    ]);
    let voices = folder.voices();

    let beside = |file: &str| {
        voices
            .beside(file)
            .into_iter()
            .map(|(language, file)| format!("{language} {file}"))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        beside("sounds/line.ogg"),
        [
            "de sounds/line.de.ogg",
            "fr sounds/line.fr.flac",
            "ko sounds/line.ko.ogg"
        ]
    );
    assert_eq!(beside("root.ogg"), ["es root.es.ogg"]);
    assert!(beside("sounds/nothing.ogg").is_empty());
    assert!(beside("../sounds/line.ogg").is_empty());
}

#[test]
fn a_game_has_voices_only_where_the_file_itself_lies_beside_them() {
    let there = beside_each(&names(&[
        "sounds/line.ogg",
        "sounds/line.de.ogg",
        "sounds/alone.fr.ogg",
        "sounds/line.it.vtt",
        "films/intro.webm",
        "films/intro.ja.opus",
        "deeper/line.ko.ogg",
    ]));

    assert_eq!(
        there.keys().map(String::as_str).collect::<Vec<_>>(),
        ["films/intro.webm", "sounds/line.ogg"]
    );
    assert_eq!(there["sounds/line.ogg"]["de"], "sounds/line.de.ogg");
    assert_eq!(there["films/intro.webm"]["ja"], "films/intro.ja.opus");
}

#[test]
fn a_voice_is_the_one_asked_for_then_the_one_the_game_is_made_in_then_the_one_named() {
    let folder = Folder::holding([
        ("line.wav", a_tone(0.5, 200.0)),
        ("line.de.wav", a_tone(0.7, 300.0)),
        ("line.en.wav", a_tone(0.6, 400.0)),
        ("short.wav", a_tone(0.2, 200.0)),
        ("short.fr.wav", a_tone(0.3, 200.0)),
        ("short.de.wav", b"nothing that can be heard".to_vec()),
        ("alone.wav", a_tone(0.4, 200.0)),
    ]);
    let voices = folder.voices();

    let heard = |file: &str, language| {
        let heard = voices
            .read(file, asked(language), false)
            .expect("something heard");
        let lasts = heard.piece.lasts().as_secs_f64();

        (heard.spoken.and_then(|spoken| spoken.heard_in), lasts)
    };

    assert_eq!(heard("line.wav", Some("de")), (Some("de"), 0.7));
    assert_eq!(heard("line.wav", Some("ja")), (Some("en"), 0.6));
    assert_eq!(heard("line.wav", None), (Some("en"), 0.6));
    assert_eq!(heard("short.wav", Some("fr")), (Some("fr"), 0.3));
    assert_eq!(heard("short.wav", Some("ja")), (None, 0.2));
    assert_eq!(heard("short.wav", Some("de")), (None, 0.2));
    assert_eq!(heard("alone.wav", Some("de")), (None, 0.4));
    assert!(voices.read("gone.wav", asked(Some("de")), false).is_err());
}

#[test]
fn a_voice_that_is_beside_nothing_is_no_voice_of_what_is_missing() {
    let folder = Folder::holding([("line.de.wav", a_tone(0.5, 200.0))]);

    assert!(
        folder
            .voices()
            .read("line.wav", asked(Some("de")), false)
            .is_err()
    );
}

#[test]
fn how_long_a_voice_lasts_is_the_longest_of_those_that_are_heard() {
    let folder = Folder::holding([
        ("line.wav", a_tone(0.5, 200.0)),
        ("line.de.wav", a_tone(0.75, 200.0)),
        ("line.fr.wav", a_tone(0.25, 200.0)),
    ]);

    let heard = folder
        .voices()
        .read("line.wav", asked(Some("fr")), false)
        .expect("a voice");
    let spoken = heard.spoken.expect("languages");

    let lasts = |others: &[Option<&'static str>], nobody_hears_it_here| {
        spoken.lasts_for_all(
            asked(Some("fr")),
            &AlsoHeardIn {
                others: others.iter().copied().collect(),
                nobody_hears_it_here,
            },
        )
    };

    assert_eq!(lasts(&[], false), 0.25);
    assert_eq!(lasts(&[Some("fr")], false), 0.25);
    assert_eq!(lasts(&[Some("de")], false), 0.75);
    assert_eq!(lasts(&[Some("ja"), None], false), 0.5);
    assert_eq!(lasts(&[Some("ja")], true), 0.5);
    assert_eq!(lasts(&[], true), 0.25);
}

#[test]
fn what_is_sung_lasts_as_long_as_the_piece_it_is_a_layer_of_or_is_left_out() {
    let folder = Folder::holding([
        ("sung.wav", a_tone(0.5, 200.0)),
        ("sung.de.wav", a_tone(0.5, 300.0)),
        ("sung.fr.wav", a_tone(0.6, 300.0)),
    ]);
    let voices = folder.voices();

    let heard_in = |language| {
        voices
            .read("sung.wav", asked(language), true)
            .expect("a layer")
            .spoken
            .expect("languages")
            .heard_in
    };

    assert_eq!(heard_in(Some("de")), Some("de"));
    assert_eq!(heard_in(Some("fr")), None);
}

#[test]
fn a_film_without_a_sound_of_its_own_is_heard_in_the_languages_that_lie_beside_it() {
    let folder = Folder::holding([
        ("intro.webm", b"a picture and no sound".to_vec()),
        ("intro.de.wav", a_tone(0.5, 200.0)),
    ]);
    let voices = folder.voices();

    let Dubbed { sound, spoken } = voices.read_for_a_film("intro.webm", 0.8, asked(Some("de")));

    assert_eq!(sound.expect("a voice").lasts().as_secs_f64(), 0.5);
    assert_eq!(spoken.expect("languages").heard_in, Some("de"));

    let Dubbed { sound, spoken } = voices.read_for_a_film("intro.webm", 0.8, asked(Some("fr")));

    assert!(sound.is_none());
    assert_eq!(spoken.expect("languages").heard_in, None);
}

#[test]
fn the_languages_of_a_game_are_those_of_its_voices_and_the_one_it_is_made_in() {
    let folder = Folder::holding([
        ("a/line.ogg", vec![]),
        ("a/line.de.ogg", vec![]),
        ("a/line.vtt", vec![]),
        ("a/line.ja.vtt", vec![]),
        ("b/deep/other.opus", vec![]),
        ("b/deep/other.fr.wav", vec![]),
        (".hidden/line.ogg", vec![]),
        (".hidden/line.it.ogg", vec![]),
    ]);
    let empty = Folder::holding([("a/line.ogg", vec![]), ("a/line.de.vtt", vec![])]);

    let there = |folder: &Folder| VoicesOfTheGame::looked_for_in(Some(&folder.0), "en").all();
    let mut without_a_project = VoicesOfTheGame::looked_for_in(None, "en");

    assert_eq!(there(&folder), BTreeSet::from(["de", "en", "fr"]));
    assert_eq!(there(&empty), BTreeSet::new());
    assert_eq!(without_a_project.all(), BTreeSet::new());

    without_a_project.are_also(BTreeSet::from(["de"]));

    assert_eq!(
        without_a_project.known_by_now(),
        BTreeSet::from(["de", "en"])
    );
}

#[test]
fn an_export_says_which_lines_lack_a_language_the_game_has_voices_in() {
    let files = names(&[
        "said/hello.ogg",
        "said/hello.de.ogg",
        "said/hello.fr.ogg",
        "said/bye.ogg",
        "said/bye.fr.ogg",
        "said/bye.en.ogg",
        "said/alone.ogg",
        "hum.ogg",
        "hum.vtt",
    ]);
    let spoken = names(&["said/hello.ogg", "said/bye.ogg", "said/alone.ogg"]);

    let told = |listed: &[&str]| {
        let listed: Vec<String> = listed.iter().map(|code| (*code).to_owned()).collect();

        Voicing::of(&files, &spoken, (&listed, "en"))
    };

    let as_they_lie = told(&[]);
    let of_french_alone = told(&["fr"]);
    let also_in_polish = told(&["pl", "fr", "de", "klingon"]);

    assert_eq!(
        as_they_lie.lacking,
        BTreeMap::from([
            ("de", names(&["said/alone.ogg", "said/bye.ogg"])),
            ("fr", names(&["said/alone.ogg"])),
        ])
    );
    assert!(as_they_lie.left_out.is_empty());

    assert_eq!(
        of_french_alone.lacking,
        BTreeMap::from([("fr", names(&["said/alone.ogg"]))])
    );
    assert_eq!(of_french_alone.left_out, names(&["said/hello.de.ogg"]));

    assert_eq!(also_in_polish.lacking["pl"], spoken);
    assert!(also_in_polish.left_out.is_empty());
}

#[test]
fn a_game_with_no_voices_of_another_language_lacks_none() {
    let files = names(&["said/hello.ogg", "said/hello.de.vtt", "alone.de.ogg"]);

    assert_eq!(
        Voicing::of(&files, &names(&["said/hello.ogg"]), (&[], "en")),
        Voicing::default()
    );
}

const ASKS: &str = r#"
fn each_frame(seconds) {
    me.name = voices_in() + voice_languages().len();
}
"#;

fn who_asks(script: &str) -> (Game, Entity) {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("asks.rhai", script)
        .expect("a script");

    let asks = game
        .world
        .spawn(Script {
            file: "asks.rhai".to_owned(),
            ..Script::default()
        })
        .id();

    (game, asks)
}

fn name_of(game: &Game, of: Entity) -> Option<&str> {
    game.world.get::<Name>(of).map(|name| name.0.as_str())
}

fn no_faults(game: &Game) {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn a_script_is_told_what_the_voices_are_in_and_a_tape_tells_it_the_same() {
    let (mut game, asks) = who_asks(ASKS);
    let mut there = VoicesOfTheGame::looked_for_in(None, "en");

    there.are_also(BTreeSet::from(["de", "fr"]));
    game.world.insert_resource(asked(Some("de")));
    game.world.insert_resource(there.clone());
    game.record();
    game.advance(STEP);
    no_faults(&game);

    assert_eq!(name_of(&game, asks), Some("de3"));

    game.world.insert_resource(asked(None));
    game.advance(STEP);

    assert_eq!(name_of(&game, asks), Some("en3"));

    let tape = game.recorded();
    let (mut again, asks_again) = who_asks(ASKS);

    again.world.insert_resource(asked(Some("fr")));
    again.world.insert_resource(there);

    let told: Vec<Option<String>> = tape
        .iter()
        .map(|frame| {
            again.replay(frame);
            name_of(&again, asks_again).map(str::to_owned)
        })
        .collect();

    assert_eq!(told, [Some("de3".to_owned()), Some("en3".to_owned())]);

    no_faults(&game);
    no_faults(&again);
}

#[test]
fn a_script_has_voices_heard_in_a_language_or_as_the_words_and_in_none_that_is_not_one() {
    let (mut game, asks) = who_asks(
        r#"
fn begins() {
    me.name = "nothing";
    set_voices_in("de");
    try { set_voices_in("klingon"); } catch { me.name = "refused"; }
}
"#,
    );

    game.advance(STEP);

    assert_eq!(name_of(&game, asks), Some("refused"));
    assert_eq!(
        game.world.get_resource::<VoicesWished>(),
        Some(&VoicesWished(Some("de")))
    );

    no_faults(&game);
}

fn many_lines(languages: &[&str]) -> Folder {
    let folder = Folder::holding([]);
    let voice = a_tone(0.01, 440.0);

    for line in 0..LINES {
        let stem = format!("said/{:02}/line-{line}", line % FOLDERS_OF_LINES);

        folder.holds(&format!("{stem}.wav"), &voice);

        for language in languages {
            folder.holds(&format!("{stem}.{language}.wav"), &voice);
        }
    }

    folder
}

#[test]
#[ignore = "it measures, and what it measures is told and not judged"]
fn what_looking_for_the_voices_of_thousands_of_lines_costs() {
    let lines: HashSet<String> = (0..LINES)
        .map(|line| format!("said/{:02}/line-{line}.wav", line % FOLDERS_OF_LINES))
        .collect();

    for languages in [&[][..], &["de", "fr", "ja"]] {
        let folder = many_lines(languages);
        let pack = folder.0.join("lines.laurus");
        let packing: Vec<Packing> = files::names_under(&folder.0)
            .into_iter()
            .map(|name| Packing {
                from: folder.0.join(&name),
                name,
            })
            .collect();

        Pack::written_with(&pack, &packing, &[]).expect("a pack");

        let in_the_pack = Roots::of(&pack.join("scene.toml"), None, &folder.0.join("nowhere"));

        for (kept, within, roots) in [
            ("files", folder.0.clone(), folder.roots()),
            ("a pack", pack, in_the_pack),
        ] {
            let voices = Voices::within(roots.clone(), Eye::default());
            let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

            let began = Instant::now();
            let of_the_game = languages_within(&within).len();
            let listed = began.elapsed();

            let began = Instant::now();
            let there: usize = lines.iter().map(|line| voices.beside(line).len()).sum();
            let looked = began.elapsed();

            let began = Instant::now();

            sounds.bring(&lines);

            println!(
                "{LINES} lines in {kept} and {} more languages: the game's {of_the_game} found in {listed:?}, {there} voices beside them in {looked:?}, all read in {:?}",
                languages.len(),
                began.elapsed()
            );
        }
    }
}

fn asks_of_it(says: &str) -> String {
    format!("laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"*.wav\"\n{says}\n")
}

fn heard_from(voices: &Voices, file: &str) -> f64 {
    voices
        .read(file, HeardIn::default(), false)
        .expect("a sound")
        .piece
        .lasts()
        .as_secs_f64()
}

#[test]
fn a_sound_is_as_long_as_what_is_left_of_it_whether_it_is_read_whole_or_streamed() {
    let folder = Folder::holding([
        ("short.wav", a_tone(2.0, 440.0)),
        ("long.wav", a_tone(40.0, 440.0)),
        ("long.ogg", a_tone(40.0, 440.0)),
        ("brought.toml", asks_of_it("loops_over = 0.5").into_bytes()),
    ]);
    let voices = folder.voices().kept_in(folder.0.join("library"));

    assert!((heard_from(&voices, "short.wav") - 1.5).abs() < 1e-9);
    assert!((heard_from(&voices, "long.wav") - 39.5).abs() < 1e-9);
    assert!((heard_from(&voices, "long.ogg") - 40.0).abs() < 1e-9);
    assert!((heard_from(&folder.voices(), "short.wav") - 2.0).abs() < 1e-9);

    let kept = fs::read_dir(folder.0.join("library/sounds")).expect("a shelf");

    assert_eq!(kept.count(), 2);
}

#[test]
fn a_voice_beside_a_film_stays_in_step_with_it_whatever_is_asked_of_sounds() {
    let folder = Folder::holding([
        ("film.webm", Vec::new()),
        ("film.de.wav", a_tone(2.0, 440.0)),
        ("brought.toml", asks_of_it("loops_over = 0.5").into_bytes()),
    ]);
    let voices = folder.voices().kept_in(folder.0.join("library"));

    let dubbed = voices.read_for_a_film("film.webm", 2.0, asked(Some("de")));
    let lasts = dubbed.sound.expect("a voice").lasts().as_secs_f64();

    assert!((lasts - 2.0).abs() < 1e-9);
}
