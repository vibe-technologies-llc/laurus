use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::world::World;
use laurus_scene::{Registry, Whole};

use super::{Asks, Claimed, Joiner, OnScreenAsked, Outcome, Plays, Trials, Tried};
use crate::{
    error::{Error, Where},
    script::Script,
    scripting::Scripting,
    tongue::{self, Host},
    verb::Refusal,
    verbs::VERBS,
};

const FILE: &str = "tests/gate.rhai";
const A_FRAME: f64 = 0.25;
const LONGEST: f64 = 60.0;

#[derive(Default)]
pub struct Stand {
    world: World,
    seconds: f64,
    asked: Vec<(String, Asks)>,
}

impl Stand {
    fn new() -> Self {
        let mut stand = Self::default();

        stand.world.spawn(Whole);
        stand
    }

    pub fn over(world: World) -> Self {
        Self {
            world,
            ..Self::default()
        }
    }
}

impl Plays for Stand {
    fn world(&mut self) -> &mut World {
        &mut self.world
    }

    fn seconds(&self) -> f64 {
        self.seconds
    }

    fn passes(&mut self, seconds: f64) -> Result<(), Refusal> {
        self.seconds += seconds;

        if self.seconds > LONGEST {
            return Err(Refusal::PlaysTooLong {
                most: Duration::from_secs_f64(LONGEST),
            });
        }

        Ok(())
    }

    fn passes_a_frame_of(&mut self, seconds: f64) -> Result<f64, Refusal> {
        let passed = seconds.min(A_FRAME);

        self.passes(passed).map(|()| passed)
    }

    fn holds(&mut self, action: &str, asks: Asks) -> Result<(), Refusal> {
        self.asked.push((action.to_owned(), asks));

        Ok(())
    }

    fn on_screen(&mut self, _: OnScreenAsked) -> Result<(), Refusal> {
        Ok(())
    }

    fn joins(&mut self, _: Option<&str>) -> Result<Joiner, Refusal> {
        Ok(Joiner(0))
    }

    fn leaves(&mut self, _: Joiner) -> Result<(), Refusal> {
        Ok(())
    }

    fn turns_to(&mut self, _: Option<Joiner>) -> Result<Option<Joiner>, Refusal> {
        Ok(None)
    }

    fn begins_tape(&mut self, tape: &str) -> Result<f64, Refusal> {
        Err(Refusal::NoTape {
            file: tape.to_owned(),
        })
    }

    fn has_left(&self) -> bool {
        false
    }

    fn may_last(&mut self, _: f64) -> Result<(), Refusal> {
        Ok(())
    }

    fn begins_chance(&mut self, _: u64) {}
}

fn read(files: &[(&str, &str)]) -> Result<Trials, Error> {
    let texts = files
        .iter()
        .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
        .collect::<BTreeMap<_, _>>();

    Trials::read(VERBS, FILE, texts)
}

fn tried(text: &str, case: &str) -> Tried {
    read(&[(FILE, text)])
        .expect("a test")
        .tries(case, Box::new(Stand::new()))
        .0
}

fn missed(text: &str, case: &str) -> (Where, String, Claimed, f64) {
    match tried(text, case).outcome {
        Outcome::Missed(missed) => (missed.at, missed.line, missed.claimed, missed.seconds),
        other => panic!("it did not miss: {other:?}"),
    }
}

#[test]
fn what_takes_nothing_and_is_not_private_is_a_case_in_the_order_it_is_written() {
    let trials = read(&[(
        FILE,
        "let scene = \"yard.toml\";\n\nfn opens() { let is_so = || true; }\n\nprivate fn helps() {}\n\nfn walks_to(where) {}\n\nfn closes() {}",
    )])
    .expect("a test");

    let cases: Vec<(&str, usize)> = trials
        .cases()
        .iter()
        .map(|case| (case.name.as_str(), case.line))
        .collect();

    assert_eq!(cases, [("opens", 3), ("closes", 9)]);
    assert_eq!(trials.scene().as_deref(), Some("yard.toml"));
}

#[test]
fn a_claim_that_does_not_hold_is_told_by_its_line_both_values_and_the_moment() {
    let text = "fn opens() {\n    wait(1.5);\n    claim_equal([1, 2.0], [1.0, 2]);\n    claim_near(3, 3.05, 0.1);\n    claim_equal(3, 4);\n    wait(5.0);\n}\nfn is_flat() {\n    claim(1 > 2);\n}\nfn is_near() { claim_near(vec(0, 0, 0), vec(0, 3, 4), 4.5); }";

    let (at, line, claimed, seconds) = missed(text, "opens");

    assert_eq!((at.line, line.as_str()), (5, "claim_equal(3, 4);"));
    assert_eq!(
        claimed,
        Claimed::Another {
            found: "3".to_owned(),
            wanted: "4".to_owned()
        }
    );
    assert!((seconds - 1.5).abs() < f64::EPSILON);
    assert_eq!(missed(text, "is_flat").2, Claimed::NotSo);
    assert!(matches!(
        missed(text, "is_near").2,
        Claimed::TooFar { within: 4.5, .. }
    ));
}

#[test]
fn a_claim_within_a_helper_of_another_file_is_told_where_it_stands_there() {
    let trials = read(&[
        (
            FILE,
            "use \"tests/helps.rhai\";\n\nfn opens() { is_right(2); }",
        ),
        (
            "tests/helps.rhai",
            "\nfn is_right(number) {\n    claim_equal(number, 3);\n}",
        ),
    ])
    .expect("a test");

    let (tried, _) = trials.tries("opens", Box::new(Stand::new()));

    match tried.outcome {
        Outcome::Missed(missed) => {
            assert_eq!(missed.file, "tests/helps.rhai");
            assert_eq!(missed.at.line, 3);
            assert_eq!(missed.line, "claim_equal(number, 3);");
        }

        other => panic!("{other:?}"),
    }
}

#[test]
fn a_wait_ends_as_soon_as_what_it_waits_for_is_so_and_fails_where_it_never_is() {
    let text = "fn comes() {\n    let asked = 0;\n    let took = wait_until({ asked += 1; asked > 3 }, 9.0);\n    claim_equal(took, 0.75);\n}\nfn never() {\n    wait_until(false, 0.9);\n}\nfn is_no_answer() { wait_until(3, 1.0); }";

    let came = tried(text, "comes").outcome;

    assert!(matches!(came, Outcome::Held), "{came:?}");

    let (at, _, claimed, seconds) = missed(text, "never");

    assert_eq!(at.line, 7);
    assert!(matches!(claimed, Claimed::NeverSo { waited } if (waited - 0.9).abs() < 1e-9));
    assert!((seconds - 0.9).abs() < 1e-9);
    assert!(matches!(
        tried(text, "is_no_answer").outcome,
        Outcome::WentWrong { .. }
    ));
}

#[test]
fn a_case_that_never_ends_is_ended_by_its_budget_whether_time_passes_in_it_or_not() {
    let text = "fn turns() {\n    loop { }\n}\nfn waits() {\n    loop { wait(1.0); }\n}\nfn waits_in_vain() {\n    loop { try { claim(false); } catch { } }\n}";

    for case in ["turns", "waits"] {
        let ended = tried(text, case).outcome;

        assert!(
            matches!(&ended, Outcome::WentWrong { error, .. } if error.at().line > 0),
            "{case}: {ended:?}"
        );
    }

    assert_eq!(missed(text, "waits_in_vain").0.line, 8);
}

#[test]
fn what_a_case_asks_for_is_told_to_who_plays_it_and_what_it_prints_is_heard() {
    let trials = read(&[(
        FILE,
        "fn runs() {\n    press(\"jump\");\n    release(\"jump\");\n    stick(\"move\", 0, 1);\n    push(\"look\", 12, -3);\n    print(\"it ran\");\n}",
    )])
    .expect("a test");

    let (tried, _) = trials.tries("runs", Box::new(Stand::new()));

    assert!(matches!(tried.outcome, Outcome::Held));
    assert_eq!(tried.printed, ["it ran"]);
}

#[test]
fn a_script_of_the_game_that_asks_for_what_is_a_tests_alone_is_refused_with_a_word() {
    let engine = tongue::engine(
        &std::sync::Arc::new(parking_lot::Mutex::new(Host::default())),
        &std::sync::Arc::new(parking_lot::Mutex::new(Vec::new())),
        VERBS,
    );

    for call in [
        "claim(true)",
        "wait(1)",
        "press(\"jump\")",
        "has_left()",
        "as_player(1) { 2 }",
        "pass_over(\"why\")",
        "may_last(1)",
        "begin_chance(1)",
    ] {
        let refused = engine
            .eval::<rhai::Dynamic>(call)
            .expect_err("it is refused")
            .to_string();

        assert!(
            refused.contains("for a test of the game alone"),
            "{refused}"
        );
    }

    engine
        .run("fn wait(seconds) { seconds * 2 }\nif wait(2) != 4 { throw \"not its own\"; }")
        .expect("a function of its own by that name is its own");
}

#[test]
fn the_reference_and_the_definitions_hold_what_a_test_can_call_and_say_that_it_is_a_tests() {
    let scripting = Scripting::of(&Registry::default().with::<Script>(), VERBS);

    let [markdown, html] = [
        scripting.reference_in_markdown(),
        scripting.reference_in_html(),
    ];
    let definitions = scripting.definitions();

    for verb in super::VERBS_OF_TESTS {
        assert!(markdown.contains(verb.name), "{}", verb.name);
        assert!(html.contains(verb.name), "{}", verb.name);
        assert!(
            definitions.contains(&format!("fn {}(", verb.name)),
            "{}",
            verb.name
        );
    }

    assert!(definitions.contains("There in a test of the game alone."));
}

#[test]
fn a_case_passed_over_ends_there_with_its_reason_cut_where_it_is_long() {
    let text = "fn skips() {\n    pass_over(\"no second card\");\n    claim(false);\n}\nfn caught() {\n    try { pass_over(\"first\"); } catch { }\n    claim(false);\n}\nfn says_too_much() {\n    let why = \"\";\n    for at in 0..300 { why += \"a\"; }\n    pass_over(why);\n}";

    let skips = tried(text, "skips").outcome;
    let caught = tried(text, "caught").outcome;
    let says_too_much = tried(text, "says_too_much").outcome;

    assert!(
        matches!(&skips, Outcome::PassedOver(why) if why == "no second card"),
        "{skips:?}"
    );
    assert!(
        matches!(&caught, Outcome::PassedOver(why) if why == "first"),
        "{caught:?}"
    );
    assert!(
        matches!(&says_too_much, Outcome::PassedOver(why) if why.chars().count() == 201),
        "{says_too_much:?}"
    );
}

#[test]
fn a_claim_that_failed_stands_though_the_case_is_passed_over_after_it() {
    let text = "fn fails() {\n    try { claim(false); } catch { }\n    pass_over(\"never mind\");\n}\nfn says_no_reason() { pass_over(3); }";

    let (at, _, claimed, _) = missed(text, "fails");
    let says_no_reason = tried(text, "says_no_reason").outcome;

    assert_eq!((at.line, claimed), (2, Claimed::NotSo));
    assert!(
        matches!(says_no_reason, Outcome::WentWrong { .. }),
        "{says_no_reason:?}"
    );
}

#[test]
fn what_is_done_before_each_case_is_no_case_and_runs_ahead_of_every_one() {
    let text = "fn before_each() { print(\"before\"); }\nfn one() { print(\"one\"); }\nfn two() { print(\"two\"); }";
    let trials = read(&[(FILE, text)]).expect("a test");

    let names: Vec<&str> = trials
        .cases()
        .iter()
        .map(|case| case.name.as_str())
        .collect();
    let (one, _) = trials.tries("one", Box::new(Stand::new()));
    let (two, _) = trials.tries("two", Box::new(Stand::new()));
    let hidden = read(&[(
        FILE,
        "private fn before_each() { print(\"b\"); }\nfn one() {}",
    )])
    .expect("a test")
    .tries("one", Box::new(Stand::new()))
    .0;
    let alone = read(&[(FILE, "fn before_each() {}")]).expect("a test");

    assert_eq!(names, ["one", "two"]);
    assert_eq!(one.printed, ["before", "one"]);
    assert_eq!(two.printed, ["before", "two"]);
    assert_eq!(hidden.printed, ["b"]);
    assert!(alone.cases().is_empty());
}

#[test]
fn a_failure_before_a_case_is_told_as_before_it_and_the_case_is_not_run() {
    let claims = tried(
        "fn before_each() {\n    claim(false);\n}\nfn one() { print(\"one\"); }",
        "one",
    );
    let breaks = tried(
        "fn before_each() {\n    this_is_not_there();\n}\nfn one() { print(\"one\"); }",
        "one",
    );
    let skips = tried(
        "fn before_each() { pass_over(\"not here\"); }\nfn one() { claim(false); }",
        "one",
    );
    let after = tried("fn before_each() {}\nfn one() { claim(false); }", "one");

    assert!(claims.is_before_the_case);
    assert!(matches!(&claims.outcome, Outcome::Missed(missed) if missed.at.line == 2));
    assert!(claims.printed.is_empty());
    assert!(breaks.is_before_the_case);
    assert!(matches!(&breaks.outcome, Outcome::WentWrong { error, .. } if error.at().line == 2));
    assert!(!skips.is_before_the_case);
    assert!(matches!(skips.outcome, Outcome::PassedOver(_)));
    assert!(!after.is_before_the_case);
}

#[test]
fn a_call_of_what_is_done_before_each_refuses_the_file() {
    for text in [
        "fn before_each() {}\nfn one() { before_each(); }",
        "fn before_each() {}\nfn helps() {\n    before_each ();\n}",
    ] {
        let refused = read(&[(FILE, text)]).err();

        assert!(
            matches!(&refused, Some(Error::CallsBeforeEach { at, .. }) if at.line > 1),
            "{refused:?}"
        );
    }

    read(&[(
        FILE,
        "fn before_each() {}\nfn one() { print(\"before_each()\"); }",
    )])
    .expect("a word of a text is no call");
}

#[test]
fn a_longest_time_of_a_file_is_seconds_above_none_and_no_more_than_the_bound() {
    let longest = |text: &str| {
        read(&[(FILE, text)])
            .expect("a test")
            .longest(Duration::from_secs(600))
    };

    let unsaid = longest("fn one() {}");
    let whole = longest("let longest = 120;");
    let part = longest("let longest = 0.5;");

    assert!(matches!(unsaid, Ok(None)));
    assert!(matches!(whole, Ok(Some(held)) if held == Duration::from_secs(120)));
    assert!(matches!(part, Ok(Some(held)) if held == Duration::from_millis(500)));

    for text in [
        "let longest = 601.0;",
        "let longest = 0;",
        "let longest = -1;",
        "let longest = \"long\";",
    ] {
        assert!(
            matches!(longest(text), Err(Error::NoSuchLongest { most: 600, .. })),
            "{text}"
        );
    }
}
