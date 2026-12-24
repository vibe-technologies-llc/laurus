use std::{fs, path::PathBuf};

use laurus_scene::{CastFile, Id, StoryFile};

use super::Scratch;
use crate::{
    document::{Document, Hand, Kept, Stands},
    error::Error,
};

const NOTHING: &str = "laurus = \"scene\"\nversion = 1\n";
const TALK: &str = "talk.toml";
const PEOPLE: &str = "people.toml";
const SAID: &str = r#"laurus = "story"
version = 1
cast = "people.toml"
begins = "greets"

[nodes.greets]
is = "talk"
lines = [{ who = "mira", says = "You came." }]
to = "asks"

[nodes.asks]
is = "question"
who = "mira"
says = "Will you pay?"
answers = [{ id = "yes", says = "Yes." }]
"#;
const CAST: &str = "laurus = \"cast\"\nversion = 1\n\n[people.mira]\nname = \"Mira\"\n";

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn with_a_talk(scratch: &Scratch) -> (Document, [PathBuf; 2]) {
    let mut document = scratch.opened(NOTHING);

    let [talk, people] = [TALK, PEOPLE].map(|file| Stands {
        file: file.to_owned(),
        path: document.path().with_file_name(file),
    });

    fs::write(&talk.path, SAID).expect("a story");
    fs::write(&people.path, CAST).expect("a cast");
    document.takes_in_a_story(&talk).expect("the talk");
    document.takes_in_a_cast(&people).expect("the people");

    (document, [talk.path, people.path])
}

fn moved(document: &Document, x: f64) -> StoryFile {
    let mut story = document.story(TALK).expect("the talk").clone();

    story.nodes.get_mut(&id("asks")).expect("it asks").x = x;
    story
}

fn renamed(document: &Document, name: &str) -> CastFile {
    let mut cast = document.cast(PEOPLE).expect("the people").clone();

    name.clone_into(&mut cast.people.get_mut(&id("mira")).expect("mira").name);
    cast
}

fn read(path: &PathBuf) -> StoryFile {
    StoryFile::read(&fs::read_to_string(path).expect("a file")).expect("a story")
}

#[test]
fn what_is_changed_in_a_story_and_its_cast_is_undone_in_order_and_written_with_the_scene() {
    let scratch = Scratch::new("story-told");
    let (mut document, [talk, people]) = with_a_talk(&scratch);
    let hand = Some(Hand(7));

    for x in [10.0, 20.0, 30.0] {
        let story = moved(&document, x);

        document.has_a_story_say(("move nodes", hand), TALK, &story);
    }

    let cast = renamed(&document, "Mira of the gate");

    document.has_a_cast_say(("rename a person", None), PEOPLE, &cast, &[]);

    assert_eq!(document.can_undo(), Some("rename a person"));

    document.undo();

    assert_eq!(renamed(&document, "Mira"), *document.cast(PEOPLE).unwrap());

    document.undo();

    assert_eq!(*document.story(TALK).unwrap(), read(&talk));
    assert_eq!(document.can_undo(), None);
    assert!(!document.is_unsaved());

    document.redo();
    document.redo();
    document.save().expect("saved");

    assert_eq!(read(&talk).nodes[&id("asks")].x, 30.0);
    assert_eq!(
        CastFile::read(&fs::read_to_string(people).expect("a file")).expect("a cast"),
        cast
    );
    assert!(!document.is_unsaved());
}

#[test]
fn a_story_and_its_cast_left_unsaved_by_a_crash_are_taken_up_again() {
    let scratch = Scratch::new("story-left");
    let (mut document, [talk, _]) = with_a_talk(&scratch);

    let story = moved(&document, 44.0);
    let cast = renamed(&document, "Mira the younger");

    document.has_a_story_say(("move nodes", None), TALK, &story);
    document.has_a_cast_say(("rename a person", None), PEOPLE, &cast, &[]);

    let kept = Kept {
        text: document.put_into_text()().expect("a text"),
        stories: document.changed_stories(),
        casts: document.changed_casts(),
        ..Kept::default()
    };
    let mut again = scratch.again();

    again.takes_up(&kept).expect("it is taken up");

    assert_eq!(again.story(TALK), Some(&story));
    assert_eq!(again.cast(PEOPLE), Some(&cast));
    assert!(again.is_unsaved());
    assert_eq!(read(&talk).nodes[&id("asks")].x, 0.0);

    again.save().expect("saved");

    assert_eq!(read(&talk), story);
}

#[test]
fn a_story_written_elsewhere_meanwhile_is_merged_node_by_node() {
    let scratch = Scratch::new("story-merged");
    let (mut document, [talk, _]) = with_a_talk(&scratch);
    let story = moved(&document, 12.0);

    document.has_a_story_say(("move nodes", None), TALK, &story);
    fs::write(&talk, SAID.replace("You came.", "So you came at last.")).expect("a story");
    document.follows_its_own_files().expect("it is followed");

    let together = document.story(TALK).expect("the talk");
    let said = &together.nodes[&id("greets")].does.spoken()[0].says;

    assert_eq!(together.nodes[&id("asks")].x, 12.0);
    assert_eq!(said, "So you came at last.");
}

#[test]
fn a_story_that_makes_no_sense_any_more_is_never_written_over() {
    let scratch = Scratch::new("story-broken");
    let (mut document, [talk, _]) = with_a_talk(&scratch);
    let torn = "laurus = \"story\"\nversion = 1\n\n[nodes.";
    let story = moved(&document, 5.0);

    document.has_a_story_say(("move nodes", None), TALK, &story);
    fs::write(&talk, torn).expect("a file");

    assert!(matches!(document.save(), Err(Error::NoStory { .. })));
    assert!(matches!(
        document.save(),
        Err(Error::StoryOfSomebodyElse { .. })
    ));
    assert_eq!(fs::read_to_string(&talk).expect("a file"), torn);
    assert!(document.is_unsaved());
}
