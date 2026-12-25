use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use laurus_scene::{
    Id, StoryFile,
    story::{Line, Sets},
};

use crate::stories::machine::{
    Asks, Comes, Hands, MOST_NODES_IN_A_STEP, MOST_NODES_SKIPPED, Stand, goes_on,
};

const A_STEP: f64 = 0.25;

#[derive(Default)]
struct Hand {
    stories: BTreeMap<String, Arc<StoryFile>>,
    does: Vec<String>,
    holds: BTreeSet<String>,
    staged: BTreeSet<String>,
    given: BTreeSet<String>,
    took: BTreeMap<String, Id>,
    shares: Vec<f64>,
}

impl Hands for Hand {
    fn story(&mut self, file: &str) -> Option<Arc<StoryFile>> {
        self.stories.get(file).cloned()
    }

    fn comes_to(&mut self, node: &Id) {
        self.does.push(node.to_string());
    }

    fn holds(&mut self, when: &str) -> bool {
        when.is_empty() || self.holds.contains(when)
    }

    fn sets(&mut self, name: &str, _: &Sets) {
        self.holds.insert(name.to_owned());
    }

    fn tells(&mut self, word: &str) {
        self.does.push(format!("tells {word}"));
    }

    fn lasts(&mut self, line: &Line) -> f64 {
        line.seconds.unwrap_or(1.0)
    }

    fn goes_on_by_itself(&mut self, line: &Line) -> bool {
        line.goes_on
    }

    fn stages(&mut self, cutscene: &Id) -> bool {
        let is_there = cutscene.as_str() != "missing";

        if is_there {
            self.staged.insert(cutscene.to_string());
        }

        is_there
    }

    fn is_staged(&mut self, cutscene: &Id) -> bool {
        self.staged.contains(cutscene.as_str())
    }

    fn skips(&mut self, cutscene: &Id) {
        self.staged.remove(cutscene.as_str());
        self.does.push(format!("skips {cutscene}"));
    }

    fn casts(&mut self) -> f64 {
        self.shares.pop().unwrap_or_default()
    }

    fn is_given(&mut self, file: &str, answer: &Id) -> bool {
        self.given.contains(&format!("{file} {answer}"))
    }

    fn gives(&mut self, file: &str, answer: &Id) {
        self.given.insert(format!("{file} {answer}"));
    }

    fn took_last(&mut self, file: &str, node: &Id) -> Option<Id> {
        self.took.get(&format!("{file} {node}")).cloned()
    }

    fn takes(&mut self, file: &str, node: &Id, way: &Id) {
        self.took.insert(format!("{file} {node}"), way.clone());
    }
}

impl Hand {
    fn with(stories: &[(&str, &str)]) -> Self {
        Self {
            stories: stories
                .iter()
                .map(|(file, nodes)| {
                    let text = format!("laurus = \"story\"\nversion = 1\nbegins = \"a\"\n{nodes}");
                    let story = StoryFile::read(&text).expect("a story");

                    ((*file).to_owned(), Arc::new(story))
                })
                .collect(),
            ..Self::default()
        }
    }

    fn goes(&mut self, stand: &mut Stand, asks: Asks) -> Comes {
        goes_on(stand, asks, A_STEP, self)
    }
}

fn beginning() -> Stand {
    Stand {
        file: "one".to_owned(),
        ..Stand::default()
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

#[test]
fn a_talk_goes_on_by_itself_where_it_says_so_and_waits_where_it_does_not() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "talk"
lines = [{ says = "By itself", goes_on = true, seconds = 0.5 }, { says = "Waits" }]
"#,
    )]);
    let mut stand = beginning();

    assert_eq!(hand.goes(&mut stand, Asks::Nothing), Comes::Waits);
    assert_eq!((stand.line, stand.seconds), (0, 0.0));

    hand.goes(&mut stand, Asks::Nothing);
    hand.goes(&mut stand, Asks::Nothing);

    assert_eq!((stand.line, stand.seconds), (1, 0.0));

    for _ in 0..100 {
        assert_eq!(hand.goes(&mut stand, Asks::Nothing), Comes::Waits);
    }

    assert_eq!((stand.line, stand.seconds), (1, 1.0));
    assert_eq!(hand.goes(&mut stand, Asks::ToGoOn), Comes::Ends);
}

#[test]
fn a_question_offers_what_its_conditions_let_and_takes_no_other_answer() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "question"
to = "c"
answers = [{ id = "yes", when = "rich", to = "b" }, { id = "no", to = "c" }]

[nodes.b]
is = "told"
word = "pays"

[nodes.c]
is = "told"
word = "leaves"
"#,
    )]);
    let mut stand = beginning();

    hand.goes(&mut stand, Asks::Nothing);

    assert_eq!(stand.offers, [id("no")]);

    assert_eq!(
        hand.goes(&mut stand, Asks::Answers(id("yes"))),
        Comes::Waits
    );
    assert_eq!(hand.goes(&mut stand, Asks::ToGoOn), Comes::Waits);
    assert_eq!(hand.goes(&mut stand, Asks::ToSkip), Comes::Waits);
    assert_eq!(hand.goes(&mut stand, Asks::Answers(id("no"))), Comes::Ends);
    assert_eq!(hand.does, ["a", "c", "tells leaves"]);
}

#[test]
fn a_question_none_of_whose_answers_can_be_given_goes_where_it_says() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "question"
to = "b"
answers = [{ id = "yes", when = "rich" }]

[nodes.b]
is = "told"
word = "leaves"
"#,
    )]);

    assert_eq!(hand.goes(&mut beginning(), Asks::Nothing), Comes::Ends);
    assert_eq!(hand.does, ["a", "b", "tells leaves"]);
}

#[test]
fn a_cutscene_is_waited_for_and_one_that_is_not_there_is_passed() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "staged"
cutscene = "missing"
to = "b"

[nodes.b]
is = "staged"
cutscene = "arrival"
to = "c"

[nodes.c]
is = "told"
word = "over"
"#,
    )]);
    let mut stand = beginning();

    assert_eq!(hand.goes(&mut stand, Asks::Nothing), Comes::Waits);
    assert_eq!(hand.goes(&mut stand, Asks::ToGoOn), Comes::Waits);
    assert_eq!(stand.node, Some(id("b")));

    hand.staged.clear();

    assert_eq!(hand.goes(&mut stand, Asks::Nothing), Comes::Ends);
    assert_eq!(hand.does, ["a", "b", "c", "tells over"]);
}

#[test]
fn skipping_does_all_on_the_way_to_the_next_question() {
    let mut hand = Hand::with(&[
        (
            "one",
            r#"
[nodes.a]
is = "talk"
lines = [{ says = "One" }, { says = "Two" }]
to = "b"

[nodes.b]
is = "set"
name = "promised"
to = "c"

[nodes.c]
is = "staged"
cutscene = "arrival"
to = "d"

[nodes.d]
is = "jump"
file = "two"
"#,
        ),
        (
            "two",
            r#"
[nodes.a]
is = "talk"
lines = [{ says = "Three" }]
to = "b"

[nodes.b]
is = "question"
answers = [{ id = "yes", when = "promised" }]
"#,
        ),
    ]);
    let mut stand = beginning();

    hand.goes(&mut stand, Asks::Nothing);

    assert_eq!(hand.goes(&mut stand, Asks::ToSkip), Comes::Waits);
    assert_eq!(stand.file, "two");
    assert_eq!(stand.offers, [id("yes")]);
    assert_eq!(hand.does, ["a", "b", "c", "skips arrival", "d", "a", "b"]);
}

#[test]
fn a_story_that_goes_round_takes_no_more_than_its_share_of_a_step() {
    let mut hand = Hand::with(&[
        (
            "one",
            "[nodes.a]\nis = \"set\"\nname = \"x\"\nto = \"b\"\n[nodes.b]\nis = \"jump\"\nfile = \"two\"",
        ),
        ("two", "[nodes.a]\nis = \"jump\"\nfile = \"one\""),
    ]);
    let mut stand = beginning();

    assert_eq!(hand.goes(&mut stand, Asks::Nothing), Comes::GoesRound);
    assert_eq!(hand.does.len(), MOST_NODES_IN_A_STEP);
    assert_eq!(hand.goes(&mut stand, Asks::ToSkip), Comes::GoesRound);
    assert_eq!(hand.does.len(), MOST_NODES_IN_A_STEP + MOST_NODES_SKIPPED);
}

#[test]
fn a_story_that_is_not_there_or_leads_nowhere_ends() {
    let mut hand = Hand::with(&[(
        "one",
        "[nodes.a]\nis = \"told\"\nword = \"on\"\nto = \"gone\"",
    )]);
    let mut lost = Stand {
        file: "none".to_owned(),
        ..Stand::default()
    };

    assert_eq!(hand.goes(&mut lost, Asks::Nothing), Comes::Ends);
    assert_eq!(hand.goes(&mut beginning(), Asks::Nothing), Comes::Ends);
    assert_eq!(hand.does, ["a", "tells on"]);
}

#[test]
fn an_answer_given_once_is_not_offered_again_and_one_with_no_other_goes_where_the_question_says() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "question"
to = "c"
answers = [{ id = "asks", once = true, locked = {}, to = "b" }]

[nodes.b]
is = "told"
word = "asked"
to = "a"

[nodes.c]
is = "told"
word = "nothing left"
"#,
    )]);
    let mut stand = beginning();

    hand.goes(&mut stand, Asks::Nothing);

    assert_eq!(stand.offers, [id("asks")]);
    assert_eq!(
        hand.goes(&mut stand, Asks::Answers(id("asks"))),
        Comes::Ends
    );
    assert_eq!(
        hand.does,
        ["a", "b", "tells asked", "a", "c", "tells nothing left"]
    );

    hand.does.clear();

    assert_eq!(hand.goes(&mut beginning(), Asks::Nothing), Comes::Ends);
    assert_eq!(hand.does, ["a", "c", "tells nothing left"]);
}

fn thrown(hand: &mut Hand, shares: &[f64]) -> Vec<String> {
    shares
        .iter()
        .map(|share| {
            hand.shares = vec![*share];
            hand.does.clear();
            hand.goes(&mut beginning(), Asks::Nothing);

            hand.does[1].clone()
        })
        .collect()
}

#[test]
fn a_chance_goes_by_the_weights_of_its_open_ways_and_never_the_same_way_twice_running() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "chance"
to = "none"
ways = [
    { id = "heavy", weight = 3.0, to = "x" },
    { id = "light", to = "y" },
    { id = "shut", weight = 100.0, when = "rich", to = "z" },
    { id = "weightless", weight = 0.0, to = "z" },
]

[nodes.x]
is = "told"
word = "x"

[nodes.y]
is = "told"
word = "y"

[nodes.z]
is = "told"
word = "z"

[nodes.none]
is = "told"
word = "none"
"#,
    )]);

    assert_eq!(
        thrown(&mut hand, &[0.5, 0.0, 0.99, 0.0]),
        ["x", "y", "x", "y"]
    );

    hand.took.clear();

    assert_eq!(thrown(&mut hand, &[0.8]), ["y"]);

    hand.took.clear();

    assert_eq!(thrown(&mut hand, &[0.74]), ["x"]);
}

#[test]
fn a_chance_with_one_way_open_takes_it_again_and_with_none_goes_where_it_says() {
    let mut hand = Hand::with(&[(
        "one",
        r#"
[nodes.a]
is = "chance"
to = "b"
ways = [{ id = "only", when = "rich", to = "c" }]

[nodes.b]
is = "told"
word = "none"

[nodes.c]
is = "told"
word = "only"
"#,
    )]);

    assert_eq!(thrown(&mut hand, &[0.0]), ["b"]);

    hand.holds.insert("rich".to_owned());

    assert_eq!(thrown(&mut hand, &[0.0, 0.0]), ["c", "c"]);
}
