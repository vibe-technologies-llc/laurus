use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread, Span, records_spans, takes_spans};
use laurus_script::{Hook, ScriptTally};

use super::{Conditions, Heard, Judge, LateFrames, judge::script_systems};
use crate::{
    console::{Given, LineAsked, Lines},
    game::Game,
};

const A_FRAME: Duration = Duration::from_millis(16);

fn judged_with_one_late_frame() -> Judge {
    let mut judge = Judge::default();
    let mut began = Instant::now();

    judge.watches("yard", Conditions::default());

    for frame in 0..80_u64 {
        let took = Duration::from_millis(if frame == 60 { 46 } else { 16 });
        let threads = [OfAThread {
            thread: 0,
            named: Some("main".into()),
            took_them: true,
            spans: vec![Span {
                name: "steps",
                began,
                took: took - Duration::from_millis(2),
                depth: 0,
                doing: Doing::Working,
            }],
            running: Vec::new(),
            missed: 0,
        }];

        judge.hears(
            Heard {
                began,
                took,
                run: None,
                threads: &threads,
                scripts: &ScriptTally::default(),
            },
            None,
        );
        began += took;
    }

    judge
}

#[test]
fn a_line_of_the_console_lists_the_late_frames_with_who_is_blamed() {
    let mut game = Game::default();

    game.world
        .resource_mut::<LateFrames>()
        .hears(&judged_with_one_late_frame());
    game.world.resource_mut::<Lines>().asks(LineAsked {
        says: "for late in late_frames() { print(late); }".to_owned(),
        to: None,
    });
    game.advance(A_FRAME);

    let answers = game.world.resource_mut::<Lines>().take_answers();

    assert_eq!(answers[0].gives, Given::Nothing);
    assert_eq!(answers[0].printed.len(), 1);
    assert!(
        answers[0].printed[0].ends_with("in yard: steps, 30.0 ms over"),
        "{:?}",
        answers[0].printed
    );
}

#[test]
fn every_script_system_is_told_by_the_game_and_every_hook_belongs_to_one() {
    let mut game = Game::default();
    let systems = script_systems();

    records_spans(true);
    game.advance(Duration::from_millis(20));

    let told: BTreeSet<&'static str> = takes_spans()
        .into_iter()
        .flat_map(|thread| thread.spans)
        .map(|span| span.name)
        .collect();

    records_spans(false);

    let mut names = BTreeSet::new();
    let mut hooks = BTreeSet::new();

    for (name, system_hooks) in systems {
        assert!(
            names.insert(name),
            "script system {name} is listed more than once"
        );
        assert!(
            told.contains(name),
            "script system {name} was not told by a frame of the game: {told:?}"
        );
        assert!(!system_hooks.is_empty(), "{name} lists no hooks");

        for &hook in system_hooks {
            hooks.insert(hook);
        }
    }

    for hook in Hook::ALL {
        assert!(
            hooks.contains(&hook),
            "hook {} belongs to no system in script_systems",
            hook.name()
        );
    }
}
