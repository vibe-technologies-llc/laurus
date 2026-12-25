use std::{
    env, fs, process,
    time::{Duration, Instant},
};

use laurus_core::{Doing, Span};
use serde_json::Value;

use super::traced;
use crate::{
    error::Error,
    profiling::{
        Frames,
        recording::{Recording, file_for, writes},
        tests::{measured, milliseconds, of_a_loader, of_the_frame, told, worked},
    },
};

const FRAME: Duration = Duration::from_millis(16);
const AWKWARD: &str = "say \"hi\"\n\\ twice";

fn held() -> (Frames, Instant) {
    let began = Instant::now();
    let mut frames = Frames::default();
    let waits = Span {
        doing: Doing::Waiting,
        ..worked("wait for the display", began + milliseconds(10), 4, 1)
    };

    let mut first = told(
        began,
        FRAME,
        1,
        vec![of_the_frame(vec![
            worked(AWKWARD, began + milliseconds(1), 3, 1),
            waits,
            worked("advance the world", began, 15, 0),
        ])],
    );
    let second_began = began + FRAME;
    let mut second = told(
        second_began,
        FRAME,
        2,
        vec![of_a_loader(vec![worked(
            "bring a model",
            began + milliseconds(5),
            20,
            0,
        )])],
    );

    first.sound = Some(0.25);
    second.measured = measured(1, Some(began + milliseconds(2)));

    frames.keeps(first);
    frames.keeps(second);

    (frames, began)
}

fn read(frames: &Frames) -> Vec<Value> {
    let parsed: Value = serde_json::from_str(&traced(&frames.copied())).expect("json");

    parsed["traceEvents"].as_array().expect("events").clone()
}

fn named<'a>(events: &'a [Value], name: &str) -> Vec<&'a Value> {
    events
        .iter()
        .filter(|event| event["ph"] == "X" && event["name"] == name)
        .collect()
}

fn thread_of(events: &[Value], number: &Value) -> String {
    let of = events
        .iter()
        .find(|event| event["name"] == "thread_name" && &event["tid"] == number)
        .expect("a named thread");

    of["args"]["name"].as_str().expect("a name").to_owned()
}

fn from_and_to(event: &Value) -> (f64, f64) {
    let from = event["ts"].as_f64().expect("a time");

    (from, from + event["dur"].as_f64().expect("a length"))
}

#[test]
fn spans_lie_on_the_tracks_of_their_threads_and_the_card_and_nest_as_they_ran() {
    let (frames, _) = held();
    let events = read(&frames);

    let outer = named(&events, "advance the world")[0];
    let inner = named(&events, AWKWARD)[0];
    let waited = named(&events, "wait for the display")[0];
    let brought = named(&events, "bring a model");
    let light = named(&events, "light")[0];

    let (from, to) = from_and_to(outer);
    let (held_from, held_to) = from_and_to(inner);

    assert_eq!(thread_of(&events, &outer["tid"]), "Main thread");
    assert_eq!(thread_of(&events, &light["tid"]), "Graphics card");
    assert_eq!(thread_of(&events, &brought[0]["tid"]), "Soon 0");
    assert_eq!(
        thread_of(&events, &named(&events, "Frame 1")[0]["tid"]),
        "Frames"
    );

    assert_eq!(brought.len(), 1);
    assert_eq!((from, to), (0.0, 15_000.0));
    assert!(from <= held_from && held_to <= to);
    assert_eq!(inner["tid"], outer["tid"]);
    assert_eq!(
        (outer["cat"].as_str(), waited["cat"].as_str()),
        (Some("work"), Some("wait"))
    );
    assert_eq!(from_and_to(light), (4000.0, 9000.0));
}

#[test]
fn how_long_frames_and_the_sound_took_are_counters() {
    let (frames, _) = held();
    let events = read(&frames);

    let counted: Vec<(&str, f64)> = events
        .iter()
        .filter(|event| event["ph"] == "C" && event["ts"] == 0.0)
        .map(|event| {
            (
                event["name"].as_str().expect("a name"),
                event["args"]["value"].as_f64().expect("a value"),
            )
        })
        .collect();

    assert_eq!(
        counted,
        [
            ("Frame, ms", 16.0),
            ("Spans missed", 0.0),
            ("Sound, % of its time", 25.0)
        ]
    );
}

#[test]
fn a_file_is_written_whole_as_json_and_a_place_that_cannot_be_written_is_told() {
    let (frames, _) = held();
    let folder = env::temp_dir().join(format!("laurus-traced-{}", process::id()));

    fs::create_dir_all(&folder).expect("a folder");

    let into = file_for(&folder.join("frames"));

    assert_eq!(into, folder.join("frames.json"));
    assert_eq!(file_for(&into), into);
    assert_eq!(
        file_for(&folder.join("main.toml")),
        folder.join("main.toml.json")
    );

    writes(&frames.copied(), &into).expect("it is written");

    let written: Value = serde_json::from_slice(&fs::read(&into).expect("a file")).expect("json");

    assert!(written["traceEvents"].is_array());

    let nowhere = into.join("inside.json");

    assert!(matches!(
        writes(&frames.copied(), &nowhere),
        Err(Error::SavingARecording { into, .. }) if into == nowhere
    ));
    assert!(matches!(writes(&[], &into), Err(Error::NothingRecorded)));

    let mut recording = Recording::default();

    recording
        .begins(frames.copied(), nowhere.clone())
        .expect("it begins");

    assert!(matches!(
        recording.begins(frames.copied(), into),
        Err(Error::RecordingGoes { into }) if into == nowhere
    ));

    let finished = loop {
        if let Some(finished) = recording.finishes() {
            break finished;
        }

        std::thread::yield_now();
    };

    assert!(finished.outcome.is_err());

    fs::remove_dir_all(&folder).ok();
}
