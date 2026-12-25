use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use egui::{Pos2, accesskit::Action};
use laurus_asset::Plain;
use laurus_platform::{Button, Key, Press, WHAT_IS_PLAYED};
use laurus_runtime::{
    Overseer as _, Stage, Wish, Wished,
    settings::{Change, NETWORK},
};
use laurus_scene::{Clock, Known, Place, Value};

use super::{
    Driven,
    aloud::{SHIFT, labels, one_that_starts},
    button, id, key_event,
    looks::WINDOWS,
    moved,
};
use crate::{
    bench::Ask,
    together::{Comes, Seat},
};

const A_YARD_FOR_TWO: &str = "laurus = \"scene\"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.someone-1]
place.at = [-2.0, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = \"someone-1\"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [2.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = \"someone-2\"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.bell-1]
place.at = [-1.0, 0.0, -6.0]
lamp = {}

[entities.bell-2]
place.at = [1.0, 0.0, -6.0]
lamp = {}

[entities.post]
place.at = [0.0, 1.0, -9.0]
lamp = {}

[entities.box]
place.at = [4.0, 0.0, -9.0]
model.file = \"box.glb\"

[entities.rings]
script.file = \"rings.rhai\"
";
const RINGS: &str = "fn begins() {
    asks(\"ring\", \"KeyR\");
}

fn each_step(seconds) {
    for player in [1, 2] {
        if pressed(\"ring\", player) {
            let bell = find(\"bell-\" + player);

            bell.place.at.y += 1.0;
        }
    }
}
";
const POOR: f32 = 2.0;
const FAR: f32 = 3.0;
const MILLISECONDS_THERE_AND_BACK_OF_A_POOR_ONE: u128 = 60;
const FRAMES_UNTIL_THE_HOST_HEARD: usize = 120;

fn at(stage: &Stage, word: &str) -> [f64; 3] {
    let world = &stage.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&id(word))
        .expect("it is known");

    world.get::<Place>(entity).expect("it is placed").at
}

fn high(stage: &Stage, word: &str) -> f64 {
    at(stage, word)[1]
}

fn files_but_what_is_cooked_and_unsaved_in(folder: &Path) -> BTreeSet<PathBuf> {
    let held = |within: &Path| -> Vec<PathBuf> {
        fs::read_dir(within)
            .expect("a folder")
            .map(|entry| entry.expect("a file").path())
            .collect()
    };
    let mut files = BTreeSet::new();
    let mut folders = vec![folder.to_owned()];

    while let Some(within) = folders.pop() {
        for path in held(&within) {
            if path.ends_with("unsaved") || path.ends_with("library") {
                continue;
            }

            if path.is_dir() {
                folders.push(path);
            } else {
                files.insert(path);
            }
        }
    }

    files
}

fn sockets_open() -> BTreeSet<PathBuf> {
    fs::read_dir("/proc/self/fd")
        .expect("what is open")
        .filter_map(|open| fs::read_link(open.ok()?.path()).ok())
        .filter(|open| open.to_string_lossy().starts_with("socket:"))
        .collect()
}

fn is_a_thread_named(name: &str) -> bool {
    fs::read_dir("/proc/self/task")
        .expect("threads")
        .filter_map(|thread| fs::read_to_string(thread.ok()?.path().join("comm")).ok())
        .any(|named| named.trim_end() == name)
}

impl Driven {
    fn of_a_yard_for_two(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), A_YARD_FOR_TWO).expect("a scene");
            fs::write(folder.join("rings.rhai"), RINGS).expect("a script");
            fs::write(folder.join("box.glb"), Plain::Box.as_glb()).expect("a model");
        })
    }

    fn joined_by_one(named: &str) -> Option<Self> {
        let mut driven = Self::of_a_yard_for_two(named)?;

        driven.press_with(SHIFT, Key::F5);
        driven.until_all_play(1);

        Some(driven)
    }

    fn until_all_play(&mut self, many: usize) {
        self.until("everyone plays", |driven| {
            let others = &driven.editor.bench.seats.others;

            others.len() == many && others.iter().all(|seat| seat.comes.is_playing())
        });
    }

    fn seat(&self, at: usize) -> &Seat {
        &self.editor.bench.seats.others[at]
    }

    fn whoever_joined(&mut self) -> &mut Stage {
        self.editor
            .together
            .stages()
            .next()
            .expect("one who joined")
    }

    fn rings(&mut self) {
        for press in [Press::Pressed, Press::Released] {
            let overseen = self.frame(&[key_event(Key::KeyR, press)]);

            self.stage
                .game
                .hear(&overseen.heard, overseen.world_in, &|_| None);
            self.frame(&[]);
        }

        for _ in 0..FRAMES_UNTIL_THE_HOST_HEARD {
            self.frame(&[]);
        }
    }

    fn bells(&self) -> [f64; 2] {
        ["bell-1", "bell-2"].map(|bell| high(&self.stage, bell))
    }

    fn moves_the_post_to(&mut self, to: [f64; 3]) {
        let document = self.editor.bench.document.as_mut().expect("a document");

        document.set(&[id("post")].into(), "place", "at", &Value::Three(to), None);
        self.frame(&[]);
    }

    fn presses_at(&mut self, at: Pos2) {
        self.frame(&[moved(at)]);
        self.frame(&[]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.frame(&[button(Button::Left, Press::Released)]);
    }

    fn is_asked_for_a_network(&mut self, network: f32) {
        self.stage.adjust(Change::Set(NETWORK, network));
    }
}

#[test]
fn two_play_over_a_bad_network_and_a_press_of_each_is_heard_under_their_number() {
    let Some(mut driven) = Driven::of_a_yard_for_two("together-heard") else {
        return;
    };

    driven.is_asked_for_a_network(POOR);
    driven.moves_the_post_to([0.0, 2.0, -9.0]);

    let sockets = sockets_open();
    let files = files_but_what_is_cooked_and_unsaved_in(&driven.folder);

    driven.press_with(SHIFT, Key::F5);

    assert!(driven.editor.bench.plays && driven.editor.is_in_the_game);

    driven.until_all_play(1);

    let seat = driven.seat(0).clone();
    let host = driven.editor.panels.viewport.shown_in;

    assert_eq!(seat.named(), "Player 2");
    assert!(seat.shown_in.is_positive() && host.is_positive());
    assert!(!seat.shown_in.intersects(host.shrink(1.0)));
    assert_eq!(driven.editor.glances(super::FRAME).len(), 1);
    assert!(!driven.editor.overlays_beneath_it().is_empty());
    assert_eq!(high(driven.whoever_joined(), "post"), 2.0);
    assert!(sockets_open().len() > sockets.len());

    while driven.whoever_joined().is_bringing().is_some() {
        driven.frame(&[]);
    }

    assert_eq!(driven.whoever_joined().missing(), BTreeSet::new());

    driven.rings();

    assert_eq!(driven.bells(), [1.0, 0.0]);

    driven.press(Key::F4);

    assert_eq!(driven.editor.together.has_the_keys(), Some(seat.joined));

    driven.rings();

    assert_eq!(driven.bells(), [1.0, 1.0]);
    assert_eq!(high(driven.whoever_joined(), "bell-2"), 1.0);

    fs::write(
        driven.folder.join("rings.rhai"),
        RINGS.replace("+= 1.0", "+= 10.0"),
    )
    .expect("a script");
    driven.moves_the_post_to([0.0, 3.0, -9.0]);

    for _ in 0..FRAMES_UNTIL_THE_HOST_HEARD {
        driven.frame(&[]);
    }

    assert_eq!(high(&driven.stage, "post"), 3.0);
    assert_eq!(high(driven.whoever_joined(), "post"), 3.0);

    driven.rings();
    driven.rings();

    assert!(driven.bells()[1] > 10.0, "{:?}", driven.bells());

    let measured = driven.seat(0).measured.expect("figures of the network");

    assert!(
        measured.there_and_back.as_millis() > MILLISECONDS_THERE_AND_BACK_OF_A_POOR_ONE,
        "{measured}"
    );
    assert!(
        driven.said().iter().any(|said| said.contains("% lost")),
        "{:?}",
        driven.said()
    );

    driven.press(Key::F5);
    driven.frame(&[]);

    assert!(!driven.editor.bench.plays);
    assert!(!driven.editor.together.is_anyone_there());
    assert_eq!(sockets_open(), sockets);
    assert_eq!(
        files_but_what_is_cooked_and_unsaved_in(&driven.folder),
        files
    );
    assert!(!is_a_thread_named("laurus-scene"));
    assert_eq!(driven.editor.glances(super::FRAME).len(), 0);
}

#[test]
fn the_keys_go_from_one_player_to_the_next_without_a_pointer_and_a_reader_is_told_who_has_them() {
    let Some(mut driven) = Driven::joined_by_one("together-keys") else {
        return;
    };
    let joined = driven.seat(0).joined;

    let told = driven.reads();

    one_that_starts(&told, "View, playing as Player 1, who hosts");
    one_that_starts(&told, "Player 2, joined");
    one_that_starts(&told, "Player 1 has the keys");

    driven.press(Key::F4);

    let told = driven.reads();
    let graft = |told: &laurus_platform::TreeUpdate| {
        told.nodes
            .iter()
            .find(|(_, node)| node.tree_id() == Some(WHAT_IS_PLAYED))
            .map(|(id, _)| *id)
            .expect("the game is told")
    };
    let (_, view) = one_that_starts(&told, "Player 2, joined");

    one_that_starts(&told, "Player 2 has the keys");

    assert_eq!(view.children().last(), Some(&graft(&told)));
    assert_eq!(told.focus, graft(&told));
    assert_eq!(driven.editor.together.has_the_keys(), Some(joined));

    driven.press(Key::F4);

    assert_eq!(driven.editor.together.has_the_keys(), None);
    assert!(driven.editor.is_in_the_game);

    driven.press(Key::Escape);

    assert!(!driven.editor.is_in_the_game && driven.editor.bench.plays);

    driven.asks_of("Player 2, joined", Action::Focus);
    driven.press(Key::Enter);

    assert!(driven.editor.is_in_the_game);
    assert_eq!(driven.editor.together.has_the_keys(), Some(joined));

    driven.press(Key::Escape);
    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);
    assert!(
        !labels(&driven.reads())
            .iter()
            .any(|said| said.starts_with("Player"))
    );
}

#[test]
fn a_click_in_the_picture_of_a_player_gives_them_the_keys() {
    let Some(mut driven) = Driven::joined_by_one("together-clicked") else {
        return;
    };
    let seat = driven.seat(0).clone();
    let host = driven.editor.panels.viewport.shown_in;

    driven.press(Key::Escape);
    driven.presses_at(seat.shown_in.center());

    assert_eq!(driven.editor.together.has_the_keys(), Some(seat.joined));

    driven.press(Key::Escape);
    driven.presses_at(host.center());

    assert_eq!(driven.editor.together.has_the_keys(), None);
    assert!(driven.editor.is_in_the_game);
}

#[test]
fn one_who_leaves_leaves_the_game_going_on() {
    let Some(mut driven) = Driven::joined_by_one("together-leaves") else {
        return;
    };

    driven.press(Key::F4);
    driven.press(Key::Escape);
    driven.asks_of("Player 2 leaves", Action::Click);
    driven.frame(&[]);

    assert!(driven.editor.bench.plays);
    assert!(!driven.editor.together.is_anyone_there());
    assert_eq!(driven.editor.together.has_the_keys(), None);

    driven.press_with(SHIFT, Key::F5);
    driven.until_all_play(1);

    assert_eq!(driven.seat(0).named(), "Player 2");
}

#[test]
fn whoever_joined_speaks_when_told_to_and_the_persons_own_microphone_stays_shut_until_turned_on() {
    let Some(mut driven) = Driven::joined_by_one("together-speaks") else {
        return;
    };
    let joined = driven.seat(0).joined;

    assert!(!driven.stage.is_the_microphone_allowed());
    assert!(!driven.whoever_joined().has_a_made_up_voice());

    driven.editor.bench.asks.push(Ask::Speaks(joined, true));
    driven.until("they speak", |driven| driven.seat(0).speaks);

    assert!(driven.whoever_joined().has_a_made_up_voice());
    assert!(!driven.stage.is_the_microphone_allowed());

    driven.editor.bench.asks.push(Ask::HearsTheMicrophone(true));
    driven.until("the microphone is heard", |driven| {
        driven.stage.is_the_microphone_allowed()
    });
    driven.editor.bench.asks.push(Ask::Stop);
    driven.until("the microphone is shut", |driven| {
        !driven.stage.is_the_microphone_allowed()
    });
}

#[test]
fn one_more_than_a_scene_has_persons_for_is_told_so() {
    let Some(mut driven) = Driven::joined_by_one("together-too-many") else {
        return;
    };

    driven.press_with(SHIFT, Key::F5);
    driven.until("nobody is left to play", |driven| {
        driven
            .editor
            .bench
            .seats
            .others
            .get(1)
            .is_some_and(|seat| seat.comes == Comes::PlaysNobody)
    });

    assert!(driven.seat(0).comes.is_playing());
}

#[test]
fn whoever_joined_hears_voices_in_the_language_the_view_is_heard_in() {
    let Some(mut driven) = Driven::joined_by_one("together-voices") else {
        return;
    };

    driven.editor.bench.speaking.voiced_in = Some("de");
    driven.frame(&[]);

    assert_eq!(driven.stage.voices_in().asked, Some("de"));
    assert_eq!(driven.whoever_joined().voices_in().asked, Some("de"));
}

#[test]
fn the_network_between_them_is_changed_while_they_play() {
    let Some(mut driven) = Driven::joined_by_one("together-network") else {
        return;
    };

    driven.press(Key::Escape);

    assert!(driven.seat(0).measured.is_none_or(|measured| {
        measured.there_and_back.as_millis() < MILLISECONDS_THERE_AND_BACK_OF_A_POOR_ONE
    }));

    driven.click_on("Network");
    driven.click_on("Far");
    driven.until("it takes longer", |driven| {
        driven
            .seat(0)
            .measured
            .is_some_and(|measured| measured.there_and_back.as_millis() > 300)
    });

    assert_eq!(driven.stage.setting(NETWORK), FAR);
}

#[test]
fn what_is_said_of_who_plays_is_whole_in_every_window() {
    let Some(mut driven) = Driven::joined_by_one("together-whole") else {
        return;
    };

    driven.is_asked_for_a_network(POOR);
    driven.press(Key::Escape);

    for many in 1..=2 {
        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} of {many} at {size:?} times {scale}"
            );

            for named in ["Player 1", "Player 2"] {
                assert!(driven.finds(named).is_some(), "{named} at {size:?}");
            }
        }

        driven.press_with(SHIFT, Key::F5);
        driven.until("one more came", |driven| {
            driven
                .editor
                .bench
                .seats
                .others
                .iter()
                .all(|seat| seat.comes != Comes::OpensTheScene)
        });
    }
}

#[test]
fn whoever_joined_stands_still_while_the_host_does_and_goes_on_with_it() {
    const WHERE_IT_FINDS_THE_BELL: usize = 8;

    let Some(mut driven) = Driven::joined_by_one("together-stands") else {
        return;
    };

    driven.press(Key::Escape);
    driven
        .editor
        .opens_a_script("rings.rhai")
        .expect("a script");
    driven.frame(&[]);
    driven.marks_line(WHERE_IT_FINDS_THE_BELL);
    driven.press(Key::F4);
    driven.press(Key::F4);
    driven.rings();
    driven.until("it stands", |driven| {
        driven.editor.bench.scripts.stood.is_some()
    });

    let clock = |driven: &mut Driven| {
        driven
            .whoever_joined()
            .game
            .world
            .resource::<Clock>()
            .since_the_start
    };
    let stood = clock(&mut driven);

    for _ in 0..30 {
        driven.frame(&[]);
    }

    assert_eq!(clock(&mut driven), stood);

    driven.press(Key::F5);

    for _ in 0..30 {
        driven.frame(&[]);
    }

    assert!(driven.editor.bench.scripts.stood.is_none());
    assert!(clock(&mut driven) > stood);
    assert!(driven.seat(0).comes.is_playing());
}

#[test]
fn whoever_joined_comes_along_where_the_host_starts_over() {
    let Some(mut driven) = Driven::joined_by_one("together-anew") else {
        return;
    };

    driven.rings();

    assert_eq!(driven.bells(), [1.0, 0.0]);

    driven
        .stage
        .game
        .world
        .resource_mut::<Wished>()
        .0
        .push(Wish::StartOver);
    driven.frame(&[]);
    driven.until_all_play(1);

    assert_eq!(driven.bells(), [0.0, 0.0]);

    driven.press(Key::F4);
    driven.rings();

    assert_eq!(driven.bells(), [0.0, 1.0]);
}

const WHERE_EVERY_GAME_STEPS: usize = 6;

fn marked_in_the_games_of_who_joined(named: &str, others: usize) -> Option<Driven> {
    let mut driven = Driven::joined_by_one(named)?;

    for _ in 1..others {
        driven.press_with(SHIFT, Key::F5);
        driven.until("one more came", |driven| {
            driven
                .editor
                .bench
                .seats
                .others
                .iter()
                .all(|seat| !matches!(seat.comes, Comes::OpensTheScene | Comes::WaitsForTheHost))
        });
    }

    driven.press(Key::Escape);
    driven
        .editor
        .opens_a_script("rings.rhai")
        .expect("a script");
    driven.frame(&[]);
    driven.marks_line(WHERE_EVERY_GAME_STEPS);

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");

    tab.mark_at_mut(WHERE_EVERY_GAME_STEPS)
        .expect("a mark")
        .asks("joined()");
    driven.until("one of them stands", |driven| {
        driven.editor.bench.scripts.stood.is_some()
    });

    Some(driven)
}

fn whose_game(driven: &Driven) -> String {
    driven
        .editor
        .bench
        .scripts
        .stood
        .as_ref()
        .and_then(|stood| stood.in_the_game_of.clone())
        .expect("one who joined stands")
}

fn takes_the_mark_away_and_runs_on(driven: &mut Driven) {
    let tab = driven.editor.bench.scripts.front_mut().expect("a script");

    tab.marks_or_not(WHERE_EVERY_GAME_STEPS);
    driven.frame(&[]);
    driven.press(Key::F5);

    for _ in 0..30 {
        driven.frame(&[]);
    }
}

#[test]
fn a_mark_stops_in_the_script_of_a_joined_game_and_everyone_stands_until_it_goes_on() {
    let Some(mut driven) = marked_in_the_games_of_who_joined("together-marked", 1) else {
        return;
    };

    let clocks = |driven: &mut Driven| {
        let host = driven.stage.game.world.resource::<Clock>().since_the_start;
        let joined = driven
            .whoever_joined()
            .game
            .world
            .resource::<Clock>()
            .since_the_start;

        (host, joined)
    };

    assert_eq!(whose_game(&driven), "Player 2");

    let stood = clocks(&mut driven);

    for _ in 0..30 {
        driven.frame(&[]);
    }

    assert_eq!(clocks(&mut driven), stood);

    driven.press(Key::F10);
    driven.until("it stands again", |driven| {
        driven.editor.bench.scripts.stood.is_some()
    });

    assert_eq!(whose_game(&driven), "Player 2");

    takes_the_mark_away_and_runs_on(&mut driven);

    assert!(driven.editor.bench.scripts.stood.is_none());
    assert!(clocks(&mut driven).0 > stood.0);
    assert!(clocks(&mut driven).1 > stood.1);
    assert!(driven.seat(0).comes.is_playing());
}

#[test]
fn a_second_joined_game_that_meets_a_mark_is_shown_after_the_first_goes_on() {
    let Some(mut driven) = marked_in_the_games_of_who_joined("together-marked-both", 2) else {
        return;
    };

    let first = whose_game(&driven);

    driven.press(Key::F5);
    driven.until("another stands", |driven| {
        driven.editor.bench.scripts.stood.is_some()
    });

    assert_ne!(whose_game(&driven), first);

    takes_the_mark_away_and_runs_on(&mut driven);

    assert!(driven.editor.bench.scripts.stood.is_none());
    assert!(driven.seat(0).comes.is_playing());
    assert_eq!(driven.editor.bench.seats.others.len(), 2);
}
