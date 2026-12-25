use std::collections::BTreeSet;

use super::{
    Answer, CastFile, Does, Fault, Line, MOST_ANSWERS, Node, NotTold, Person, Sets, StoryFile, Way,
    Why,
};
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

pub const BY_CHANCE: &str = r#"laurus = "story"
version = 1
begins = "asks"

[nodes.asks]
is = "question"
answers = [
    { id = "once", says = "Once.", once = true, locked = {}, to = "throws" },
    { id = "shut", key = "talk.shut", when = "rich", locked = { says = "Too poor." } },
    { id = "barred", says = "Barred.", locked = { key = "talk.why" } },
]

[nodes.throws]
is = "chance"
to = "asks"
ways = [
    { id = "heads", weight = 2.5, to = "asks" },
    { id = "tails", when = "rich" },
]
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
fn what_is_locked_or_given_once_and_the_ways_of_a_chance_are_read_and_written_as_the_same() {
    let story = StoryFile::read(BY_CHANCE).expect("a story");
    let Does::Question { answers, .. } = &story.nodes[&id("asks")].does else {
        panic!("it is a question");
    };
    let Does::Chance { ways, to } = &story.nodes[&id("throws")].does else {
        panic!("it is a chance");
    };

    assert_eq!(
        StoryFile::read(&story.written()).expect("the same story"),
        story
    );
    assert_eq!(story.faults(), []);
    assert!(answers[0].once && answers[0].locked == Some(Why::default()));
    assert!(!answers[1].once);
    assert_eq!(
        answers[1].locked.as_ref().map(|why| &*why.says),
        Some("Too poor.")
    );
    assert_eq!(ways[0].weight, Some(2.5));
    assert_eq!(ways[1].weighs(), 1.0);
    assert_eq!(*to, Some(id("asks")));
    assert_eq!(story.given_once(), BTreeSet::from([id("once")]));
    assert_eq!(
        story.nodes[&id("asks")].does.keys(),
        ["talk.shut", "talk.why"]
    );
    assert_eq!(story.nodes[&id("throws")].does.conditions(), ["", "rich"]);
}

#[test]
fn a_story_that_says_nothing_new_is_written_with_none_of_the_new_keys() {
    let written = promise().written();

    assert!(
        !["locked", "once", "weight", "ways"]
            .iter()
            .any(|key| written.contains(key))
    );
}

#[test]
fn a_chance_and_what_is_given_once_say_what_they_lack() {
    let text = r#"laurus = "story"
version = 1
begins = "a"

[nodes.a]
is = "chance"

[nodes.b]
is = "chance"
ways = [
    { id = "none", weight = 0.0 },
    { id = "less", weight = -1.0, to = "gone" },
]

[nodes.c]
is = "question"
answers = [{ id = "silent", once = true }]
"#;
    let story = StoryFile::read(text).expect("a story though it is not finished");

    assert_eq!(
        story.faults(),
        [
            Fault::ChancesNothing { node: id("a") },
            Fault::WeighsNothing {
                node: id("b"),
                way: id("none")
            },
            Fault::WeighsNothing {
                node: id("b"),
                way: id("less")
            },
            Fault::LeadsToNothing {
                node: id("b"),
                to: id("gone")
            },
            Fault::OnceOnNothing {
                node: id("c"),
                answer: id("silent")
            },
        ]
    );
}

#[test]
fn ways_that_cannot_be_are_refused() {
    let with = |node: &str| format!("laurus = \"story\"\nversion = 1\n[nodes.a]\n{node}");
    let ways: String = (0..=super::MOST_WAYS)
        .map(|nth| format!("{{ id = \"w{nth}\" }},"))
        .collect();

    assert_eq!(
        refused(&with(&format!("is = \"chance\"\nways = [{ways}]"))),
        ("ways".to_owned(), Misread::AreTooMany)
    );
    assert_eq!(
        refused(&with(
            "is = \"chance\"\nways = [{ id = \"a\", weight = nan }]"
        )),
        ("weight of way 1".to_owned(), Misread::IsOutOfRange)
    );
    assert_eq!(
        refused(&with(
            "is = \"chance\"\nways = [{ id = \"a\" }, { id = \"a\" }]"
        )),
        ("id of way 2".to_owned(), Misread::IsTakenAlready)
    );
    assert_eq!(
        refused(&with("is = \"talk\"\nonce = true")),
        ("once".to_owned(), Misread::HasNoSuchField)
    );
    assert_eq!(
        refused(&with(
            "is = \"question\"\nanswers = [{ id = \"a\", locked = { seen = 1 } }]"
        )),
        (
            "seen of locked of answer 1".to_owned(),
            Misread::HasNoSuchField
        )
    );
}

#[test]
fn a_way_is_added_wired_and_named_and_an_answer_given_once_has_a_name_of_its_own() {
    let [.., chance] = Does::begun();
    let [_, question, ..] = Does::begun();
    let mut story = StoryFile::default();
    let mut chance = chance;
    let mut question = question;

    let way = chance.adds_a_way().expect("a way");
    let next = chance.adds_a_way().expect("another way");
    let answer = question
        .adds_an_answer(&story.given_once())
        .expect("an answer");
    let throws = story
        .adds(Node::at(0.0, 0.0, chance), "chance")
        .expect("a chance");
    let asks = story
        .adds(Node::at(280.0, 0.0, question.clone()), "question")
        .expect("a question");
    let again = story
        .adds(Node::at(560.0, 0.0, question), "question")
        .expect("another question");

    story
        .joins((&throws, &Way::Chanced(next.clone())), Some(&asks))
        .expect("a wire of a way");

    assert_eq!([way.as_str(), next.as_str()], ["way", "way-2"]);
    assert_eq!(Way::named("way:way-2"), Some(Way::Chanced(next)));
    assert_eq!(story.nodes[&throws].does.leads_to(), [&asks]);
    assert_eq!(story.a_name_given_once(&again, &answer), id("answer-2"));

    story.removes(&BTreeSet::from([again]));

    assert_eq!(story.a_name_given_once(&asks, &answer), answer);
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

fn promise() -> StoryFile {
    StoryFile::read(PROMISE).expect("a story")
}

#[test]
fn a_story_is_made_from_nothing_by_adding_nodes_and_joining_them() {
    let [talk, mut question, ..] = Does::begun();
    let mut story = StoryFile::default();

    let first = question
        .adds_an_answer(&BTreeSet::new())
        .expect("a first answer");
    let second = question
        .adds_an_answer(&BTreeSet::new())
        .expect("a second answer");
    let greets = story
        .adds(Node::at(0.0, 0.0, talk.clone()), "talk")
        .expect("a talk");
    let asks = story
        .adds(Node::at(280.0, 0.0, question), "question")
        .expect("a question");
    let leaves = story
        .adds(Node::at(560.0, 0.0, talk), "talk")
        .expect("another talk");

    story
        .joins((&greets, &Way::Then), Some(&asks))
        .expect("a wire");
    story
        .joins((&asks, &Way::Answered(second.clone())), Some(&leaves))
        .expect("a wire of an answer");

    assert_eq!(story.begins, Some(id("talk")));
    assert_eq!((leaves.as_str(), first.as_str()), ("talk-2", "answer"));
    assert_eq!(second, id("answer-2"));
    assert_eq!(
        story.nodes[&asks].does.ways(),
        [
            (Way::Answered(first), None),
            (Way::Answered(second), Some(&leaves)),
            (Way::Then, None),
        ]
    );
    assert_eq!(
        StoryFile::read(&story.written()).expect("the same story"),
        story
    );
}

#[test]
fn a_wire_that_cannot_be_is_refused_and_the_story_stays() {
    let mut story = promise();

    assert_eq!(
        story.joins((&id("greets"), &Way::Then), Some(&id("nobody"))),
        Err(NotTold::IsNotThere)
    );
    assert_eq!(
        story.joins((&id("greets"), &Way::Otherwise), Some(&id("asks"))),
        Err(NotTold::LeadsNowhere)
    );
    assert_eq!(
        story.joins((&id("leaves"), &Way::Then), Some(&id("asks"))),
        Err(NotTold::LeadsNowhere)
    );
    assert_eq!(story, promise());
}

#[test]
fn every_way_is_known_by_its_name() {
    let ways = [Way::Then, Way::Otherwise, Way::Answered(id("yes"))];

    for way in ways {
        assert_eq!(Way::named(&way.name()), Some(way));
    }

    assert_eq!(Way::named("in"), None);
    assert_eq!(Way::named("answer:Yes!"), None);
}

#[test]
fn what_led_to_a_node_follows_its_name_and_is_cut_as_it_goes() {
    let mut story = promise();

    let called = story.calls(&id("greets"), "hails").expect("a name");

    story.calls(&id("asks"), "wonders").expect("a name");

    assert_eq!(story.begins, Some(called.clone()));
    assert_eq!(story.nodes[&called].does.leads_to(), [&id("wonders")]);
    assert_eq!(
        story.calls(&called, "wonders"),
        Err(NotTold::IsTaken),
        "two nodes are called the same"
    );
    assert_eq!(story.calls(&called, "Hails!"), Err(NotTold::IsNoName));

    story.removes(&BTreeSet::from([called, id("leaves")]));

    assert_eq!(story.begins, None);
    assert_eq!(story.faults(), [Fault::BeginsNowhere]);
    assert!(story.nodes[&id("watches")].does.leads_to().is_empty());
}

#[test]
fn nodes_taken_in_from_a_copy_are_joined_among_themselves_alone() {
    let mut story = promise();

    let copied = story.copies(&BTreeSet::from([id("weighs"), id("marks")]));

    let taken = story.takes_in(&copied, [10.0, 20.0]).expect("room");

    assert_eq!(taken, BTreeSet::from([id("marks-2"), id("weighs-2")]));
    assert_eq!(story.nodes.len(), 10);
    assert_eq!(
        story.nodes[&id("weighs-2")].does.ways(),
        [(Way::Then, None), (Way::Otherwise, Some(&id("marks-2")))]
    );
    assert_eq!(story.nodes[&id("marks-2")].x, 10.0);
    assert_eq!(story.begins, promise().begins);
}

#[test]
fn a_question_holds_no_more_answers_than_can_be() {
    let mut question = Does::begun()[1].clone();

    for _ in 0..MOST_ANSWERS {
        question
            .adds_an_answer(&BTreeSet::new())
            .expect("room for an answer");
    }

    assert_eq!(
        question.adds_an_answer(&BTreeSet::new()),
        Err(NotTold::TooManyAnswers)
    );
}

#[test]
fn what_two_change_of_a_story_is_kept_of_both() {
    let before = promise();
    let (mut mine, mut theirs) = (before.clone(), before.clone());
    let asks = id("asks");

    mine.nodes.get_mut(&asks).expect("it asks").x = 900.0;
    mine.removes(&BTreeSet::from([id("opens")]));
    theirs
        .joins((&asks, &Way::Then), Some(&id("marks")))
        .expect("a wire");
    theirs.calls(&id("leaves"), "goes").expect("a name");
    theirs.cast = "others.toml".to_owned();

    let together = mine.taking_what_changed(&before, &theirs);

    assert_eq!(together.cast, "others.toml");
    assert_eq!(together.nodes[&asks].x, 900.0);
    assert_eq!(
        together.nodes[&asks].does.ways().last(),
        Some(&(Way::Then, Some(&id("marks"))))
    );
    assert!(together.nodes.contains_key(&id("goes")));
    assert!(!together.nodes.contains_key(&id("opens")));
    assert!(!together.nodes.contains_key(&id("leaves")));
}

#[test]
fn a_node_another_made_of_another_kind_is_taken_whole() {
    let before = promise();
    let (mut mine, mut theirs) = (before.clone(), before.clone());
    let pays = id("pays");

    mine.nodes.get_mut(&pays).expect("it pays").x = 7.0;
    theirs.nodes.get_mut(&pays).expect("it pays").does = Does::Told {
        word: "paid".to_owned(),
        to: None,
    };

    assert_eq!(
        mine.taking_what_changed(&before, &theirs).nodes[&pays],
        theirs.nodes[&pays]
    );
}

#[test]
fn what_two_change_of_a_cast_is_kept_of_both() {
    let before = CastFile::read(PEOPLE).expect("a cast");
    let (mut mine, mut theirs) = (before.clone(), before.clone());

    mine.people.get_mut(&id("mira")).expect("mira").name = "Mira of the gate".to_owned();
    mine.adds(Person::default(), "The Smith").expect("room");
    theirs.people.get_mut(&id("mira")).expect("mira").group = "far".to_owned();
    theirs.people.remove(&id("guard"));

    let together = mine.taking_what_changed(&before, &theirs);
    let mira = &together.people[&id("mira")];

    assert_eq!(
        (mira.name.as_str(), mira.group.as_str()),
        ("Mira of the gate", "far")
    );
    assert!(together.people.contains_key(&id("the-smith")));
    assert!(!together.people.contains_key(&id("guard")));
}

#[test]
fn a_person_or_a_mood_called_anew_is_followed_by_who_speaks() {
    let mut story = promise();
    let mut cast = CastFile::read(PEOPLE).expect("a cast");
    let (mira, greets) = (id("mira"), id("greets"));

    let elder = cast.calls(&mira, "elder").expect("a name");

    assert!(story.has_a_person_called(&mira, &elder));
    assert!(!story.has_a_person_called(&mira, &elder));
    assert!(cast.people.contains_key(&elder) && !cast.people.contains_key(&mira));
    assert_eq!(cast.calls(&elder, "guard"), Err(NotTold::IsTaken));

    let person = cast.people.get_mut(&elder).expect("the elder");
    let calm = person
        .calls_a_mood(&id("glad"), "calm")
        .expect("another name");

    assert!(story.has_a_mood_called((&elder, &id("glad")), &calm));

    let spoken = story.nodes[&greets].does.spoken()[0];

    assert_eq!(
        (spoken.who.as_ref(), spoken.mood.as_str()),
        (Some(&elder), "calm")
    );
}

#[test]
fn an_answer_begins_with_nothing_but_its_id() {
    let answer = Answer::called(id("yes"));

    assert!(answer.says.is_empty() && answer.key.is_empty() && answer.when.is_empty());
    assert_eq!(answer.to, None);
}
