use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With};
use laurus_input::Input;
use laurus_scene::{Id, Scene};
use laurus_script::{Faults, Said, Script, Scripts, script_keeps_the};

use super::{Contents, MOST_BYTES_RECORDED, Record, keeper::Keeper, read, text_of};
use crate::{
    error::Error,
    game::{Game, Taped},
    settings::MOST_BYTES,
};

const A_FRAME: Duration = Duration::from_millis(16);
const LESS_THAN_IT_RESTS: Duration = Duration::from_millis(200);
const COUNTS_ITS_RUNS: &str = r#"
let runs = 0;
let steps = 0;
let seen = [];

fn begins() {
    if recorded("runs") != () { runs = recorded("runs"); }

    runs += 1;
    record("runs", runs);
}

fn each_step(seconds) {
    steps += 1;

    if steps % 10 == 0 {
        record("steps", if recorded("steps") == () { 1 } else { recorded("steps") + 1 });
        seen.push(recorded("steps"));
    }
}
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-record-{named}-{}", process::id()));

        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).expect("a folder");

        Self(folder)
    }

    fn scene(&self) -> PathBuf {
        self.0.join("steps/scene.toml")
    }

    fn record(&self) -> Record {
        Record::of_the_game_of(&self.scene(), None, &self.0)
    }

    fn path(&self) -> PathBuf {
        super::path_for(&self.scene(), None, &self.0)
    }

    fn holds(&self, text: &str) {
        let path = self.path();

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn scripted(script: &str, record: Record) -> Game {
    let mut game = Game::default();

    game.world.insert_resource(record);
    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", script)
        .expect("a script");
    game.world.spawn(Script {
        file: "a.rhai".to_owned(),
        ..Script::default()
    });

    game
}

fn begun(script: &str, record: Record) -> Game {
    begins(scripted(script, record))
}

fn begins(mut game: Game) -> Game {
    game.begin(&Scene::default()).expect("it begins");

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    game
}

fn of(game: &Game, name: &str) -> Option<Said> {
    game.world.resource::<Record>().of(name).cloned()
}

fn keeps(game: &mut Game, variable: &str) -> Said {
    let mut scripted = game.world.query_filtered::<Entity, With<Script>>();

    let entity = scripted.single(&game.world).expect("one script");

    script_keeps_the(&game.world, entity, variable).expect("a variable")
}

#[test]
fn what_a_script_records_is_there_in_the_next_run_of_the_game_and_nowhere_among_its_saves() {
    const RECORDS: &str = r#"
        let found = ();

        fn begins() {
            found = recorded("best");
            record("best", #{ seconds: 41.25, way: ["roof", vec(1, 2, 3)], falls: 3, clean: true, by: () });
            record("gone", 1);
            record("gone", ());
        }
    "#;

    let scratch = Scratch::new("next-run");
    let best = Said::Table(
        [
            ("seconds".to_owned(), Said::Number(41.25)),
            (
                "way".to_owned(),
                Said::List(vec![
                    Said::Text("roof".to_owned()),
                    Said::Vector([1.0, 2.0, 3.0].into()),
                ]),
            ),
            ("falls".to_owned(), Said::Count(3)),
            ("clean".to_owned(), Said::Flag(true)),
            ("by".to_owned(), Said::Nothing),
        ]
        .into(),
    );

    let mut first = begun(RECORDS, scratch.record());

    assert_eq!(keeps(&mut first, "found"), Said::Nothing);

    drop(first);

    let mut second = begun(RECORDS, scratch.record());

    assert_eq!(keeps(&mut second, "found"), best);
    assert_eq!(of(&second, "gone"), None);

    let written = fs::read_to_string(scratch.path()).expect("a record");
    let named = scratch.path();
    let named = named.file_stem().and_then(|name| name.to_str());

    assert!(
        written.starts_with("laurus = \"record\"\nversion = 1\n"),
        "{written}"
    );
    assert_eq!(named.and_then(Id::new), None);
}

#[test]
fn what_is_recorded_over_and_over_is_written_at_once_and_then_once_in_a_while() {
    let scratch = Scratch::new("rests");
    let path = scratch.path();
    let one = |count| Arc::new(Contents::from([("one".to_owned(), Said::Count(count))]));

    let keeper = Keeper::at(path.clone());
    let begun = Instant::now();

    keeper.takes(one(0));

    while !path.exists() {
        sleep(Duration::from_millis(1));
    }

    for count in 1..=1000 {
        keeper.takes(one(count));
    }

    sleep(LESS_THAN_IT_RESTS);

    let meanwhile = read(&path).expect("a record");
    let has_rested = begun.elapsed() > 4 * LESS_THAN_IT_RESTS;

    keeper.waits_until_written();

    assert!(has_rested || meanwhile == *one(0), "{meanwhile:?}");
    assert_eq!(read(&path).expect("a record"), *one(1000));
}

#[test]
fn what_makes_no_sense_as_a_record_is_neither_read_nor_written_over() {
    type Is = fn(&Error) -> bool;

    let scratch = Scratch::new("damaged");
    let path = scratch.path();
    let long = "a".repeat(MOST_BYTES_RECORDED);
    let headed = |rest: &str| format!("laurus = \"record\"\nversion = 1\n{rest}");

    let damaged: [(String, Is); 7] = [
        ("[recorded".to_owned(), |error| {
            matches!(error, Error::Record { .. })
        }),
        (
            "laurus = \"save\"\nversion = 1\n[recorded]\n".to_owned(),
            |error| matches!(error, Error::Record { .. }),
        ),
        (
            "laurus = \"record\"\nversion = 2\n[recorded]\n".to_owned(),
            |error| {
                matches!(
                    error,
                    Error::Record {
                        source: laurus_scene::Error::FromTheFuture { held: 2, .. },
                        ..
                    }
                )
            },
        ),
        (headed("recorded = 3\n"), |error| {
            matches!(error, Error::Record { .. })
        }),
        (headed(""), |error| matches!(error, Error::Record { .. })),
        (
            headed(&format!("[recorded]\nlong = \"{long}\"\n")),
            |error| matches!(error, Error::RecordTooLarge { .. }),
        ),
        (" ".repeat(MOST_BYTES as usize + 1), |error| {
            matches!(error, Error::ReadingARecord { .. })
        }),
    ];

    for (text, is_it) in damaged {
        scratch.holds(&text);

        let refused = read(&path).expect_err("no record");

        assert!(is_it(&refused), "{refused:?}");

        let game = begun(COUNTS_ITS_RUNS, scratch.record());

        assert_eq!(of(&game, "runs"), Some(Said::Count(1)));

        drop(game);

        assert_eq!(fs::read_to_string(&path).expect("a file"), text);
    }
}

#[test]
fn what_makes_no_sense_among_what_is_recorded_is_left_out_alone() {
    let scratch = Scratch::new("in-part");

    scratch.holds(
        r#"laurus = "record"
        version = 1

        [recorded]
        best = 41.5
        never = inf
        day = 2025-12-21
        forgotten = { nothing = true }
        "#,
    );

    let read = read(&scratch.path()).expect("a record");

    assert_eq!(
        read,
        Contents::from([("best".to_owned(), Said::Number(41.5))])
    );
}

#[test]
fn what_could_not_be_read_again_or_is_too_much_is_refused_and_changes_nothing() {
    let mut game = begun(
        r#"
        let refused = [];

        fn begins() {
            record("best", 1.5);

            let deep = 1;
            for each in 0..40 { deep = [deep]; }

            let long = "0123456789abcdef";
            for each in 0..8 { long += long; }

            for what in [[me], 1.0 / 0.0, deep] {
                try { record("best", what); } catch(why) { refused.push(why); }
            }

            for each in 0..40 {
                try { record(`long-${each}`, long); } catch(why) { refused.push(each); break; }
            }

            for each in 0..40 { record(`long-${each}`, ()); }

            for each in 0..1100 {
                try { record(`name-${each}`, true); } catch(why) { refused.push(each); break; }
            }
        }
        "#,
        Record::default(),
    );

    let Said::List(refused) = keeps(&mut game, "refused") else {
        panic!("a list");
    };

    assert_eq!(refused.len(), 5, "{refused:?}");
    assert_eq!(refused[3..], [Said::Count(15), Said::Count(1023)]);
    assert_eq!(of(&game, "best"), Some(Said::Number(1.5)));
}

fn at_another_rate(tape: &[Taped]) -> Vec<Taped> {
    let record = tape[0].record.clone();
    let steps: Vec<Input> = tape.iter().flat_map(|taped| taped.steps.clone()).collect();

    steps
        .chunks(3)
        .enumerate()
        .map(|(index, steps)| Taped {
            passed: Duration::from_nanos(steps.len() as u64 * 1_000_000_000 / 60 + 1),
            steps: steps.to_vec(),
            record: record.clone().filter(|_| index == 0),
            ..Taped::default()
        })
        .collect()
}

#[test]
fn a_tape_plays_the_same_at_any_rate_whatever_is_recorded_on_the_machine_that_plays_it() {
    let recorder = Scratch::new("recorder");
    let player = Scratch::new("player");

    recorder.holds(&text_of(&Contents::from([
        ("runs".to_owned(), Said::Count(7)),
        ("steps".to_owned(), Said::Count(100)),
    ])));
    player.holds(&text_of(&Contents::from([(
        "runs".to_owned(),
        Said::Count(30),
    )])));

    let mut played = begun(COUNTS_ITS_RUNS, recorder.record());

    played.record();

    for _ in 0..90 {
        played.advance(A_FRAME);
    }

    let tape = played.recorded();
    let ends = ["runs", "steps", "seen"].map(|variable| keeps(&mut played, variable));

    assert_eq!(ends[0], Said::Count(8));

    for tape in [at_another_rate(&tape), tape] {
        let mut replayed = scripted(COUNTS_ITS_RUNS, player.record());

        replayed.has_the_record_of_a_tape(&tape);

        let mut replayed = begins(replayed);

        for taped in &tape {
            replayed.replay(taped);
        }

        let again = ["runs", "steps", "seen"].map(|variable| keeps(&mut replayed, variable));

        assert_eq!(again, ends);
        assert_eq!(of(&replayed, "steps"), of(&played, "steps"));
    }

    assert_eq!(
        read(&player.path()).expect("a record"),
        Contents::from([("runs".to_owned(), Said::Count(30))])
    );
}

#[test]
fn a_tape_played_in_a_game_that_keeps_a_record_writes_nothing_of_it() {
    let scratch = Scratch::new("replayed");
    let mut played = begun(COUNTS_ITS_RUNS, Record::default());

    played.record();

    for _ in 0..30 {
        played.advance(A_FRAME);
    }

    let tape = played.recorded();
    let mut replayed = begun(COUNTS_ITS_RUNS, scratch.record());

    for taped in &tape {
        replayed.replay(taped);
    }

    assert_eq!(of(&replayed, "steps"), Some(Said::Count(2)));

    drop(replayed);

    assert_eq!(
        read(&scratch.path()).expect("a record"),
        Contents::from([("runs".to_owned(), Said::Count(1))])
    );
}
