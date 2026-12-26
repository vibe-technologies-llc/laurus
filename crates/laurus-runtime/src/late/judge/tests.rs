use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread, Span};
use laurus_script::{Hook, OfAHook, ScriptTally};

use super::{Blame, Conditions, Heard, Judge, Late, Logged, MOST_LATE_KEPT, Sort};

const FRAME: Duration = Duration::from_millis(16);

#[derive(Clone, Copy)]
struct Told {
    name: &'static str,
    from: u64,
    took: u64,
    depth: u16,
    doing: Doing,
}

struct Game {
    judge: Judge,
    now: Instant,
    run: u64,
    logged: Vec<Logged>,
}

const fn work(name: &'static str, from: u64, took: u64, depth: u16) -> Told {
    Told {
        name,
        from,
        took,
        depth,
        doing: Doing::Working,
    }
}

const fn wait(name: &'static str, from: u64, took: u64, depth: u16) -> Told {
    Told {
        doing: Doing::Waiting,
        ..work(name, from, took, depth)
    }
}

fn thread(named: &str, took_them: bool, began: Instant, told: &[Told]) -> OfAThread {
    OfAThread {
        thread: u32::from(!took_them),
        named: Some(named.into()),
        took_them,
        spans: told
            .iter()
            .map(|told| Span {
                name: told.name,
                began: began + Duration::from_millis(told.from),
                took: Duration::from_millis(told.took),
                depth: told.depth,
                doing: told.doing,
            })
            .collect(),
        running: Vec::new(),
        missed: 0,
    }
}

impl Game {
    fn new() -> Self {
        let mut judge = Judge::default();

        judge.watches("yard", Conditions::default());

        Self {
            judge,
            now: Instant::now(),
            run: 0,
            logged: Vec::new(),
        }
    }

    fn frame_of(&mut self, took: u64, threads: &[(&str, &[Told])], card: &[(&'static str, u64)]) {
        let took = Duration::from_millis(took);
        let threads: Vec<OfAThread> = threads
            .iter()
            .map(|&(named, told)| thread(named, named == "main", self.now, told))
            .collect();
        let passes: Vec<(&'static str, Duration)> = card
            .iter()
            .map(|&(name, took)| (name, Duration::from_millis(took)))
            .collect();

        self.run += 1;

        let scripts = ScriptTally::default();
        let heard = Heard {
            began: self.now,
            took,
            run: (!card.is_empty()).then_some(self.run),
            threads: &threads,
            scripts: &scripts,
        };
        let card = (!passes.is_empty()).then_some((self.run, passes.as_slice()));

        self.logged.extend(self.judge.hears(heard, card));
        self.now += took;
    }

    fn frame(&mut self, took: u64, main: &[Told]) {
        self.frame_of(took, &[("main", main)], &[]);
    }

    fn usual(&mut self, frames: u32) {
        for _ in 0..frames {
            self.frame(16, &ORDINARY);
        }
    }

    fn late(&self) -> Vec<Late> {
        self.judge.kept().cloned().collect()
    }

    fn blamed(&self) -> Vec<Blame> {
        self.judge.kept().map(|late| late.blame.clone()).collect()
    }
}

const ORDINARY: [Told; 3] = [
    work("steps", 0, 6, 0),
    work("draw", 6, 4, 0),
    wait("wait for the display", 10, 6, 0),
];

fn over(sort: Sort, name: &'static str, by: u64) -> Blame {
    Blame::Over {
        sort,
        name,
        by: Duration::from_millis(by),
    }
}

fn is_about(blame: &Blame, sort: Sort, name: &str, by: u64) -> bool {
    matches!(
        blame,
        Blame::Over { sort: found, name: named, by: over }
            if *found == sort
                && *named == name
                && over.abs_diff(Duration::from_millis(by)) < Duration::from_millis(1)
    )
}

#[test]
fn one_long_span_is_blamed_for_the_frame_it_made_late() {
    let mut game = Game::new();

    game.usual(120);
    game.frame(
        46,
        &[
            work("steps", 0, 36, 0),
            work("draw", 36, 4, 0),
            wait("wait for the display", 40, 6, 0),
        ],
    );

    let late = game.late();

    assert_eq!(late.len(), 1);
    assert_eq!(late[0].scene.as_ref(), "yard");
    assert_eq!(late[0].usual, FRAME);
    assert!(
        is_about(&late[0].blame, Sort::Span, "steps", 30),
        "{late:?}"
    );
    assert_eq!(
        late[0].to_string(),
        "46.0 ms where 16.0 is usual, in yard: steps, 30.0 ms over"
    );
}

#[test]
fn what_only_holds_another_is_not_blamed_for_what_it_holds() {
    let mut game = Game::new();
    let ordinary = [work("advance the world", 0, 10, 0), work("sort", 2, 4, 1)];
    let slow = [work("advance the world", 0, 40, 0), work("sort", 2, 34, 1)];

    for _ in 0..120 {
        game.frame(16, &ordinary);
    }

    game.frame(46, &slow);

    assert!(is_about(&game.blamed()[0], Sort::Span, "sort", 30));
}

#[test]
fn what_waits_for_systems_on_other_threads_is_not_blamed_for_them() {
    let mut game = Game::new();
    let systems = "TaskPool (2)";
    let ordinary: [(&str, &[Told]); 2] = [
        ("main", &[work("advance the world", 0, 10, 0)]),
        (systems, &[work("heading", 1, 8, 0)]),
    ];

    for _ in 0..120 {
        game.frame_of(16, &ordinary, &[]);
    }

    game.frame_of(
        46,
        &[
            ("main", &[work("advance the world", 0, 40, 0)]),
            (systems, &[work("heading", 1, 38, 0)]),
        ],
        &[],
    );

    assert!(is_about(&game.blamed()[0], Sort::Span, "heading", 30));
}

#[test]
fn what_is_read_on_a_thread_that_does_not_make_frames_is_not_blamed() {
    let mut game = Game::new();

    game.usual(120);
    game.frame_of(
        46,
        &[
            ("main", &ORDINARY),
            ("laurus-soon-0", &[work("bring a model", 0, 40, 0)]),
        ],
        &[],
    );

    assert_eq!(game.blamed(), [Blame::Nothing]);
}

#[test]
fn a_frame_too_long_with_nothing_over_its_usual_says_so() {
    let mut game = Game::new();

    game.usual(120);
    game.frame(60, &ORDINARY);

    assert_eq!(game.blamed(), [Blame::Nothing]);
    assert!(
        game.late()[0]
            .to_string()
            .ends_with("nothing was over its usual")
    );
}

#[test]
fn a_wait_that_grew_says_for_what_it_waited() {
    let mut game = Game::new();

    game.usual(120);
    game.frame(
        46,
        &[
            work("steps", 0, 6, 0),
            work("draw", 6, 4, 0),
            wait("wait for the display", 10, 36, 0),
        ],
    );

    assert_eq!(
        game.blamed(),
        [over(Sort::Wait, "wait for the display", 30)]
    );
}

#[test]
fn a_card_pass_told_frames_later_is_blamed_over_the_wait_for_it() {
    let mut game = Game::new();
    let passes = [("geometry", 3), ("trace_light", 5)];
    let waits = [work("draw", 0, 4, 0), wait("wait for the device", 4, 12, 0)];
    let behind = [work("draw", 0, 4, 0), wait("wait for the device", 4, 42, 0)];
    let mut told = Vec::new();

    for run in 1..=130_u64 {
        let is_slow = run == 125;
        let spans = if is_slow { &behind[..] } else { &waits[..] };
        let took = Duration::from_millis(if is_slow { 46 } else { 16 });
        let threads = [thread("main", true, game.now, spans)];
        let passed = run.checked_sub(3).map(|of| {
            let slow = if of == 125 { 35 } else { passes[1].1 };

            (
                of,
                [
                    (passes[0].0, Duration::from_millis(passes[0].1)),
                    (passes[1].0, Duration::from_millis(slow)),
                ],
            )
        });

        told.extend(game.judge.hears(
            Heard {
                began: game.now,
                took,
                run: Some(run),
                threads: &threads,
                scripts: &ScriptTally::default(),
            },
            passed.as_ref().map(|(of, passes)| (*of, &passes[..])),
        ));
        game.now += took;
    }

    assert_eq!(told.len(), 1);
    assert!(
        is_about(&told[0].late.blame, Sort::Pass, "trace_light", 30),
        "{told:?}"
    );
}

#[test]
fn a_card_that_never_answers_does_not_hold_the_frames_back() {
    let mut game = Game::new();

    for run in 1..=60_u64 {
        let took = if run == 45 { 50 } else { 16 };
        let threads = [thread("main", true, game.now, &ORDINARY)];

        game.judge.hears(
            Heard {
                began: game.now,
                took: Duration::from_millis(took),
                run: Some(run),
                threads: &threads,
                scripts: &ScriptTally::default(),
            },
            None,
        );
        game.now += Duration::from_millis(took);
    }

    assert_eq!(game.late().len(), 1);
}

#[test]
fn a_game_that_is_slow_all_along_is_not_told_each_frame() {
    let mut game = Game::new();

    for _ in 0..300 {
        game.frame(50, &[work("steps", 0, 45, 0)]);
    }

    assert_eq!(game.late(), []);
}

#[test]
fn the_first_frames_of_a_scene_are_not_told() {
    let mut game = Game::new();

    game.usual(5);
    game.frame(200, &ORDINARY);
    game.usual(120);

    assert_eq!(game.late(), []);
}

#[test]
fn the_first_after_a_pause_another_size_or_a_stop_in_a_script_are_not_told() {
    let conditions = [
        Conditions {
            is_paused: true,
            ..Conditions::default()
        },
        Conditions {
            size: [1920, 1080],
            ..Conditions::default()
        },
        Conditions {
            is_stopped_in_a_script: true,
            ..Conditions::default()
        },
    ];

    for conditions in conditions {
        let mut game = Game::new();

        game.usual(120);
        game.judge.watches("yard", conditions);
        game.frame(200, &ORDINARY);

        assert_eq!(game.late(), []);
    }

    let mut game = Game::new();

    game.usual(120);
    game.judge.watches("yard", Conditions::default());
    game.frame(200, &ORDINARY);

    assert_eq!(game.late().len(), 1);
}

#[test]
fn the_usual_follows_a_game_that_becomes_slower_for_good() {
    let mut game = Game::new();
    let slower = [work("steps", 0, 33, 0)];

    game.usual(120);

    for _ in 0..600 {
        game.frame(33, &slower);
    }

    let told = game.judge.revision();

    for _ in 0..300 {
        game.frame(33, &slower);
    }

    assert!(told > 0);
    assert_eq!(game.judge.revision(), told);
}

#[test]
fn no_more_late_frames_are_kept_than_a_few_tens_and_the_log_is_not_filled() {
    let mut game = Game::new();

    game.usual(120);

    for _ in 0..100 {
        game.frame(46, &ORDINARY);
        game.usual(20);
    }

    let seconds = game.now.duration_since(game.late()[0].began).as_secs();
    let kept_back: u32 = game.logged.iter().map(|logged| logged.kept_back).sum();

    assert_eq!(game.late().len(), MOST_LATE_KEPT);
    assert_eq!(game.judge.revision(), 100);
    assert!(game.logged.len() > 1);
    assert!(
        game.logged.len() < 12,
        "{} lines in {seconds} s",
        game.logged.len()
    );
    assert!(kept_back > 80);
}

#[test]
fn nothing_is_judged_of_a_game_that_is_not_watched() {
    let mut game = Game::new();

    game.judge.starts_over();
    game.usual(120);
    game.frame(200, &ORDINARY);

    assert_eq!(game.late(), []);
}

#[test]
fn a_late_frame_blamed_on_scripts_names_the_file_and_hook_that_took_most_of_it() {
    let mut game = Game::new();

    for _ in 0..120 {
        game.frame(
            16,
            &[
                work("scripts_each_frame", 0, 2, 0),
                work("draw", 2, 4, 0),
                wait("wait for the display", 6, 10, 0),
            ],
        );
    }

    let took = Duration::from_millis(46);
    let threads = [thread(
        "main",
        true,
        game.now,
        &[
            work("scripts_each_frame", 0, 32, 0),
            work("draw", 32, 4, 0),
            wait("wait for the display", 36, 10, 0),
        ],
    )];
    let scripts = ScriptTally {
        hooks: vec![
            OfAHook {
                file: Arc::from("heavy.rhai"),
                hook: Hook::EachFrame,
                calls: 2,
                nanoseconds: 28_000_000,
                longest_nanoseconds: 20_000_000,
                operations: 120_000,
                most_operations: 90_000,
                worst_entity: None,
            },
            OfAHook {
                file: Arc::from("light.rhai"),
                hook: Hook::EachFrame,
                calls: 1,
                nanoseconds: 1_000_000,
                longest_nanoseconds: 1_000_000,
                operations: 500,
                most_operations: 500,
                worst_entity: None,
            },
            OfAHook {
                file: Arc::from("other.rhai"),
                hook: Hook::Touches,
                calls: 1,
                nanoseconds: 40_000_000,
                longest_nanoseconds: 40_000_000,
                operations: 150_000,
                most_operations: 150_000,
                worst_entity: None,
            },
        ],
        others: None,
    };

    game.judge.hears(
        Heard {
            began: game.now,
            took,
            run: None,
            threads: &threads,
            scripts: &scripts,
        },
        None,
    );

    let late = game.late();

    assert_eq!(late.len(), 1);
    assert!(matches!(
        &late[0].blame,
        Blame::Script {
            name: "scripts_each_frame",
            file,
            hook: Hook::EachFrame,
            by,
        } if &**file == "heavy.rhai"
            && by.abs_diff(Duration::from_millis(30)) < Duration::from_millis(1)
    ));

    let said = late[0].to_string();

    assert!(
        said.ends_with("in yard: scripts_each_frame (heavy.rhai each_frame), 30.0 ms over"),
        "{said}"
    );
}
