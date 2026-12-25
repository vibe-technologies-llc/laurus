use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use laurus_runtime::{Event, Game, Kept, Key, Press, Scenario, Stage, Story};
use laurus_scene::{Id, Known, Place, Scene};
use laurus_script::Said;

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const SECONDS_PLAYED: f64 = 18.0;
const GOES_ON: Key = Key::Enter;
const DOWN: Key = Key::ArrowDown;
const FOR_THE_WORD: [(f64, Key); 12] = [
    (3.0, GOES_ON),
    (4.0, DOWN),
    (4.2, DOWN),
    (4.5, GOES_ON),
    (5.0, GOES_ON),
    (5.5, GOES_ON),
    (9.0, DOWN),
    (9.2, DOWN),
    (9.5, GOES_ON),
    (10.5, GOES_ON),
    (16.0, GOES_ON),
    (17.0, GOES_ON),
];

fn at_the_gate() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/gate.toml")
}

fn id(id: &str) -> Id {
    Id::new(id).expect("an id")
}

fn story(game: &Game) -> &Story {
    let talk = game.world.resource::<Known>().entity(&id("talk"));

    game.world
        .get::<Story>(talk.expect("it is known"))
        .expect("a story")
}

fn swung(scene: &Scene) -> f32 {
    scene.entities[&id("hinge")]
        .part::<Place>()
        .expect("a place")
        .bearing
}

#[test]
fn the_talk_at_the_gate_ends_as_one_snapshot_at_every_frame_rate_and_when_its_tape_is_replayed() {
    let scratch = Scratch::with_a_scene();
    let open = || {
        Scenario::open(&at_the_gate(), &scratch.folders(), Game::default())
            .expect("the talk at the gate plays")
    };
    let played = |frames_a_second: u32| {
        let mut played = open();
        let mut presses = FOR_THE_WORD.iter().peekable();
        let mut released = None;
        let mut nodes = vec![String::new()];

        played.game.record();

        for frame in 0..(SECONDS_PLAYED * f64::from(frames_a_second)) as u32 {
            let now = f64::from(frame) / f64::from(frames_a_second);
            let mut events: Vec<Event> = released
                .take()
                .map(|key| Event::Key {
                    key,
                    press: Press::Released,
                })
                .into_iter()
                .collect();

            if let Some((_, key)) = presses.next_if(|(at, _)| *at <= now) {
                events.push(Event::Key {
                    key: *key,
                    press: Press::Pressed,
                });
                released = Some(*key);
            }

            played.advance(Duration::from_secs(1) / frames_a_second, &events);

            let node = story(&played.game).node.clone();

            if nodes.last() != Some(&node) {
                nodes.push(node);
            }
        }

        let tape = played.game.recorded();
        let mut replayed = open();

        replayed.replay(&tape);

        assert_eq!(
            played.snapshot(),
            replayed.snapshot(),
            "{frames_a_second} frames a second"
        );

        let kept = played.game.world.resource::<Kept>().clone();

        (played.snapshot(), kept, nodes)
    };

    let [slow, usual, fast] = [30, 60, 144].map(played);

    assert_eq!(
        usual.2,
        [
            "", "greets", "asks", "tells", "asks", "nods", "opens", "waves", ""
        ]
    );
    assert_eq!(
        usual.1.0.get("heard_the_word"),
        Some(&Said::Flag(true)),
        "{:?}",
        usual.1
    );
    assert_eq!(usual.1.0.get("gate_is_open"), Some(&Said::Flag(true)));
    assert_eq!(usual.1.0.get("coins"), None, "nothing was paid");
    assert_eq!(swung(&usual.0), -5.0);
    assert_eq!(slow, usual);
    assert_eq!(usual, fast);
}

const CHANCES: &str = r#"laurus = "story"
version = 1
begins = "throws"

[nodes.throws]
is = "chance"
ways = [
    { id = "one", weight = 2.0, to = "one" },
    { id = "two", to = "two" },
    { id = "three", to = "three" },
]

[nodes.one]
is = "set"
name = "ones"
by = 1
to = "waits"

[nodes.two]
is = "set"
name = "twos"
by = 1
to = "waits"

[nodes.three]
is = "set"
name = "threes"
by = 1
to = "waits"

[nodes.waits]
is = "talk"
lines = [{ says = "Again.", seconds = 0.5, goes_on = true }]
to = "throws"
"#;

const A_ROOM_OF_CHANCES: &str = r#"laurus = "scene"
version = 1

[entities.talk]
story = { file = "chances.toml", plays = true }
"#;

#[test]
fn a_chance_goes_the_same_way_at_every_frame_rate_and_when_its_tape_is_replayed() {
    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("chances.scene.toml");

    fs::write(scratch.path("chances.toml"), CHANCES).expect("a story");
    fs::write(&scene, A_ROOM_OF_CHANCES).expect("a scene");

    let open =
        || Scenario::open(&scene, &scratch.folders(), Game::default()).expect("the chances play");
    let played = |frames_a_second: u32| {
        let mut played = open();
        let mut counts = [0.0; 3];
        let mut taken = Vec::new();

        played.game.record();

        for _ in 0..6 * frames_a_second {
            played.advance(Duration::from_secs(1) / frames_a_second, &[]);

            let kept = &played.game.world.resource::<Kept>().0;
            let now = ["ones", "twos", "threes"].map(|name| match kept.get(name) {
                Some(Said::Number(number)) => *number,
                _ => 0.0,
            });

            taken.extend((0..3).filter(|way| now[*way] > counts[*way]));
            counts = now;
        }

        let tape = played.game.recorded();
        let mut replayed = open();

        replayed.replay(&tape);

        assert_eq!(
            played.snapshot(),
            replayed.snapshot(),
            "{frames_a_second} frames a second"
        );

        let kept = played.game.world.resource::<Kept>().clone();

        assert_eq!(replayed.game.world.resource::<Kept>(), &kept);

        (taken, kept)
    };

    let [slow, fast] = [30, 144].map(played);

    assert_eq!(slow, fast);
    assert_eq!(slow.0.len(), 12, "{:?}", slow.0);
    assert!(
        slow.0.windows(2).all(|pair| pair[0] != pair[1]),
        "{:?}",
        slow.0
    );
}

#[test]
fn a_talk_saved_at_its_question_comes_back_to_it_and_its_answer_opens_the_gate() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = id("asked");
    let asked = |stage: &mut Stage, change: &dyn Fn(&mut Story)| {
        let talk = stage.game.world.resource::<Known>().entity(&id("talk"));
        let mut story = stage
            .game
            .world
            .get_mut::<Story>(talk.expect("it is known"))
            .expect("a story");

        change(&mut story);
    };

    let mut stage = Stage::open(&gpu, &at_the_gate(), &scratch.folders(), Game::default())
        .expect("the talk at the gate plays");

    stage.wait_for_what_is_coming();
    asked(&mut stage, &|story| story.asked = "skip".to_owned());
    stage.play_for(Duration::from_millis(200));

    let before = story(&stage.game).clone();

    stage.save(&slot, None).expect("it is being saved");
    asked(&mut stage, &|story| story.answered = "leaves".to_owned());
    stage.play_for(Duration::from_secs(4));

    assert_eq!(before.node, "asks");
    assert_eq!(before.offers, "enters\nwonders\npays\nleaves");
    assert!(!story(&stage.game).plays);

    stage.load(&slot, Game::default()).expect("it comes back");
    stage.wait_for_what_is_coming();

    assert_eq!(*story(&stage.game), before);

    asked(&mut stage, &|story| story.answered = "pays".to_owned());
    stage.play_for(Duration::from_millis(100));
    asked(&mut stage, &|story| story.asked = "on".to_owned());
    stage.play_for(Duration::from_secs(5));

    let kept = &stage.game.world.resource::<Kept>().0;

    assert_eq!(kept.get("coins"), Some(&Said::Number(0.0)));
    assert_eq!(kept.get("gate_is_open"), Some(&Said::Flag(true)));
    assert_eq!(story(&stage.game).node, "waves");
}
