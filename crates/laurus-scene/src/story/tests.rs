use std::collections::BTreeSet;

use super::{CastFile, Does, Fault, Line, Node, Sets, StoryFile};
use crate::{error::Error, id::Id, nodes::Misread, value::Value};

pub const PROMISE: &str = r#"laurus = "story"
version = 1
cast = "people.toml"
begins = "greets"

[nodes.greets]
is = "talk"
x = 0.0
y = 40.5
to = "asks"

[[nodes.greets.lines]]
who = "mira"
key = "talk.greets"
says = "You came."
voice = "voices/greets.ogg"
mood = "glad"
seconds = 2.5
goes_on = true

[[nodes.greets.lines]]
says = "She waits."

[nodes.asks]
is = "question"
x = 200.0
y = 40.5
who = "mira"
says = "Will you pay?"
to = "leaves"

[[nodes.asks.answers]]
id = "yes"
key = "talk.yes"
says = "Yes."
when = "gold >= 3"
to = "pays"

[[nodes.asks.answers]]
id = "no"
says = "No."
to = "weighs"

[nodes.pays]
is = "set"
name = "gold"
by = -3.0
to = "marks"

[nodes.marks]
is = "set"
name = "promise"
value = "kept"
to = "opens"

[nodes.weighs]
is = "if"
when = "not angry"
to = "leaves"
otherwise = "marks"

[nodes.opens]
is = "told"
word = "gate"
to = "watches"

[nodes.watches]
is = "staged"
cutscene = "arrival"
to = "leaves"

[nodes.leaves]
is = "jump"
file = "farewell.toml"
"#;

pub const PEOPLE: &str = r#"laurus = "cast"
version = 1

[people.mira]
key = "people.mira"
name = "Mira"
group = "voices"
portrait = "mira.png"

[people.mira.moods]
glad = "mira-glad.png"

[people.guard]
name = "The guard"
"#;

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn refused(text: &str) -> (String, Misread) {
    match StoryFile::read(text) {
        Err(Error::NodeSaysWrong { field, why, .. } | Error::FileSaysWrong { field, why, .. }) => {
            (field, why)
        }

        read => panic!("{read:?} is not refused as it should be"),
    }
}

#[test]
fn a_story_is_read_and_written_as_the_same() {
    let story = StoryFile::read(PROMISE).expect("a story");

    assert_eq!(
        StoryFile::read(&story.written()).expect("the same story"),
        story
    );
    assert!(StoryFile::is_one(&story.written()));
    assert!(story.faults().is_empty(), "{:?}", story.faults());
    assert_eq!(story.nodes.len(), 8);

    let Does::Talk { lines, to } = &story.nodes[&id("greets")].does else {
        panic!("it greets by a talk");
    };

    assert_eq!(lines[0].seconds, Some(2.5));
    assert!(lines[0].goes_on && !lines[1].goes_on);
    assert_eq!(*to, Some(id("asks")));
    assert_eq!(story.nodes[&id("asks")].x, 200.0);
}

#[test]
fn a_cast_is_read_and_written_as_the_same_and_knows_its_faces_by_mood() {
    let cast = CastFile::read(PEOPLE).expect("a cast");
    let mira = &cast.people[&id("mira")];

    assert_eq!(
        CastFile::read(&cast.written()).expect("the same cast"),
        cast
    );
    assert_eq!(mira.portrait_in("glad"), "mira-glad.png");
    assert_eq!(mira.portrait_in("weary"), "mira.png");
    assert_eq!(
        cast.portraits(),
        BTreeSet::from(["mira.png".to_owned(), "mira-glad.png".to_owned()])
    );
    assert_eq!(cast.keys().count(), 1);
}

#[test]
fn a_story_names_its_cast_its_voices_and_the_stories_it_jumps_to_and_follows_them_when_renamed() {
    let story = StoryFile::read(PROMISE).expect("a story");
    let renamed = story
        .renamed(|file| (file == "voices/greets.ogg").then(|| "voices/hello.ogg".to_owned()))
        .expect("a voice was renamed");

    assert_eq!(
        story.files(),
        BTreeSet::from(["farewell.toml", "people.toml", "voices/greets.ogg"].map(str::to_owned))
    );
    assert_eq!(renamed.voices().collect::<Vec<_>>(), ["voices/hello.ogg"]);
    assert!(story.renamed(|_| None).is_none());
}

#[test]
fn what_a_story_does_not_know_is_refused_by_its_node_and_field() {
    let with = |node: &str| format!("laurus = \"story\"\nversion = 1\n[nodes.a]\n{node}");

    assert_eq!(
        refused(&with("is = \"sings\"")),
        ("is".to_owned(), Misread::IsNoSort)
    );
    assert_eq!(
        refused(&with("is = \"jump\"\nto = \"b\"")),
        ("to".to_owned(), Misread::HasNoSuchField)
    );
    assert_eq!(
        refused(&with("is = \"jump\"\nx = nan")),
        ("x".to_owned(), Misread::IsOutOfRange)
    );
    assert_eq!(
        refused(&with("is = \"set\"\nvalue = 1\nby = 1")),
        ("by".to_owned(), Misread::IsTakenAlready)
    );
    assert_eq!(
        refused(&with(
            "is = \"talk\"\nlines = [{ says = \"a\" }, { says = 1 }]"
        )),
        ("says of line 2".to_owned(), Misread::IsOfAnotherKind)
    );
    assert_eq!(
        refused(&with(
            "is = \"question\"\nanswers = [{ id = \"a\" }, { id = \"a\" }]"
        )),
        ("id of answer 2".to_owned(), Misread::IsTakenAlready)
    );
    assert_eq!(
        refused(&with("is = \"question\"\nanswers = [{ says = \"a\" }]")),
        ("id of answer 1".to_owned(), Misread::IsNoName)
    );
    assert_eq!(
        refused("laurus = \"story\"\nversion = 1\nends = \"a\""),
        ("ends".to_owned(), Misread::HasNoSuchField)
    );
    assert_eq!(
        refused("laurus = \"story\"\nversion = 1\n[nodes.\"A b\"]\nis = \"jump\""),
        ("A b".to_owned(), Misread::IsNoName)
    );
}

#[test]
fn a_story_with_more_than_can_be_is_refused() {
    let lines = "{ says = \"a\" },".repeat(super::MOST_LINES + 1);
    let answers: String = (0..=super::MOST_ANSWERS)
        .map(|nth| format!("{{ id = \"a{nth}\" }},"))
        .collect();
    let nodes: String = (0..=super::MOST_NODES)
        .map(|nth| format!("n{nth} = {{ is = \"jump\" }}\n"))
        .collect();
    let head = "laurus = \"story\"\nversion = 1\n";

    assert_eq!(
        refused(&format!(
            "{head}[nodes.a]\nis = \"talk\"\nlines = [{lines}]"
        )),
        ("lines".to_owned(), Misread::AreTooMany)
    );
    assert_eq!(
        refused(&format!(
            "{head}[nodes.a]\nis = \"question\"\nanswers = [{answers}]"
        )),
        ("answers".to_owned(), Misread::AreTooMany)
    );
    assert_eq!(
        refused(&format!("{head}[nodes]\n{nodes}")),
        ("nodes".to_owned(), Misread::AreTooMany)
    );
    assert_eq!(
        refused(&format!(
            "{head}[nodes.a]\nis = \"talk\"\nlines = [{{ says = \"{}\" }}]",
            "a".repeat(super::LONGEST_WORDS + 1)
        )),
        ("says of line 1".to_owned(), Misread::IsTooLong)
    );
}

#[test]
fn a_story_that_is_not_finished_is_read_and_says_what_it_lacks() {
    let text = r#"laurus = "story"
version = 1
begins = "nobody"

[nodes.a]
is = "talk"
to = "gone"

[nodes.b]
is = "question"

[nodes.c]
is = "staged"
"#;
    let story = StoryFile::read(text).expect("a story though it is not finished");

    assert_eq!(
        story.faults(),
        [
            Fault::BeginsAtNothing { id: id("nobody") },
            Fault::SaysNothing { node: id("a") },
            Fault::LeadsToNothing {
                node: id("a"),
                to: id("gone")
            },
            Fault::AsksNothing { node: id("b") },
            Fault::StagesNothing { node: id("c") },
        ]
    );
    assert_eq!(StoryFile::default().faults(), [Fault::BeginsNowhere]);
}

#[test]
fn a_variable_is_set_to_a_flag_a_number_or_a_word_or_moved_by_a_number() {
    let sets = |said: &str| {
        let text = format!(
            "laurus = \"story\"\nversion = 1\n[nodes.a]\nis = \"set\"\nname = \"v\"\n{said}"
        );
        let story = StoryFile::read(&text).expect("a story");

        match &story.nodes[&id("a")].does {
            Does::Set { sets, .. } => sets.clone(),
            does => panic!("{does:?} sets nothing"),
        }
    };

    assert_eq!(sets(""), Sets::To(Value::Flag(true)));
    assert_eq!(sets("value = false"), Sets::To(Value::Flag(false)));
    assert_eq!(sets("value = 3"), Sets::To(Value::Number(3.0)));
    assert_eq!(
        sets("value = \"red\""),
        Sets::To(Value::Text("red".to_owned()))
    );
    assert_eq!(sets("by = -1"), Sets::By(-1.0));
}

#[test]
fn an_empty_line_is_written_as_nothing_more_than_that_it_is_there() {
    let story = StoryFile {
        nodes: [(
            id("a"),
            Node::at(
                0.0,
                0.0,
                Does::Talk {
                    lines: vec![Line::default()],
                    to: None,
                },
            ),
        )]
        .into(),
        ..StoryFile::default()
    };

    assert_eq!(
        StoryFile::read(&story.written()).expect("the same story"),
        story
    );
}
