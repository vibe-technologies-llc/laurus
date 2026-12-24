use std::collections::BTreeSet;

use egui::{Pos2, Rect, accesskit::Action, pos2, vec2};
use laurus_platform::Key;
use laurus_scene::{
    Id, StoryFile,
    nodes::{A_SOCKET, HEAD},
    story::{Does, Node, Way},
};

use super::{Driven, aloud::one_that_starts, id};
use crate::{
    bench::Ask,
    document::OwnFile,
    panels::{
        canvas::FITS,
        story::{
            ADDS_A_NODE, LINES_SHOWN, NODES_OF_A_STORY, SHOWS_THE_SIDEBAR, WIDE,
            people::ADDS_A_MOOD,
            side::{ADDS_A_LINE, ADDS_AN_ANSWER, MAKES_A_CAST},
            sidebar::ADDS_A_PERSON,
        },
    },
};

const TALK: &str = "stories/story.toml";
const GAP: f32 = 40.0;
const MOST_STOPS: usize = 300;

impl Driven {
    fn with_a_story(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        driven.editor.bench.makes_a_story(None);

        for _ in 0..4 {
            driven.frame(&[]);
        }

        assert_eq!(driven.editor.bench.storying.open.as_deref(), Some(TALK));

        Some(driven)
    }

    fn told_story(&self) -> &StoryFile {
        self.document().story(TALK).expect("a story")
    }

    fn told_node(&self, word: &str) -> &Node {
        self.told_story()
            .nodes
            .get(&id(word))
            .unwrap_or_else(|| panic!("{word} is not among {:?}", self.told_story().nodes.keys()))
    }

    fn leads_on(&self, word: &str, way: &Way) -> Option<String> {
        self.told_node(word)
            .does
            .ways()
            .into_iter()
            .find(|(of, _)| of == way)
            .and_then(|(_, to)| to.map(ToString::to_string))
    }

    fn box_of(&mut self, word: &str) -> Rect {
        let told = self.reads();
        let (_, node) = one_that_starts(&told, &format!("{word}, "));
        let bounds = node.bounds().expect("bounds");

        Rect::from_min_max(
            pos2(bounds.x0 as f32, bounds.y0 as f32),
            pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    fn way_out_of(&mut self, word: &str, at: usize) -> Pos2 {
        let lines = match &self.told_node(word).does {
            Does::Talk { lines, .. } => lines.len().min(LINES_SHOWN),
            _ => 1,
        };
        let boxed = self.box_of(word);
        let zoom = boxed.width() / WIDE;
        let row = (lines + at) as f32 + 0.5;

        pos2(
            boxed.right(),
            boxed.top() + (HEAD as f32 + A_SOCKET as f32 * row) * zoom,
        )
    }

    fn stands_among_the_story_with(&mut self, sought: &str) {
        self.asks_of(NODES_OF_A_STORY, Action::Focus);
        self.adds_by_keys(sought);

        assert!(self.editor.bench.storying.is_worked_in);
    }

    fn click_what_is_told(&mut self, starts: &str) {
        let told = self.reads();
        let (_, node) = one_that_starts(&told, starts);
        let bounds = node.bounds().expect("bounds");

        self.click(pos2(
            (bounds.x0 + bounds.x1) as f32 * 0.5,
            (bounds.y0 + bounds.y1) as f32 * 0.5,
        ));
        self.frame(&[]);
    }

    fn writes_with_the_pointer(&mut self, named: &str, text: &str) {
        self.click_what_is_told(named);
        self.press_with_control(Key::KeyA);
        self.types(text);
        self.press(Key::Enter);
        self.frame(&[]);
    }

    fn tabs_to(&mut self, starts: &str) {
        let mut seen = Vec::new();

        for _ in 0..MOST_STOPS {
            let stood = self.stands_on();

            if stood.starts_with(starts) {
                return;
            }

            seen.push(stood);
            self.press(Key::Tab);
        }

        panic!("Tab never comes to {starts}, only to {seen:?}");
    }

    fn writes_by_keys(&mut self, named: &str, text: &str) {
        self.tabs_to(named);
        self.press_with_control(Key::KeyA);
        self.types(text);
        self.press(Key::Enter);
        self.frame(&[]);
    }

    fn picks_by_keys(&mut self, named: &str, choice: &str) {
        self.tabs_to(named);
        self.press(Key::Space);
        self.tabs_to(choice);
        self.press(Key::Space);
        self.frame(&[]);
    }

    fn adds_by_keys(&mut self, sought: &str) {
        self.press(Key::KeyA);
        self.frame(&[]);
        self.types(sought);
        self.press(Key::Enter);
        self.frame(&[]);
        self.frame(&[]);
    }

    fn undoes_everything(&mut self) {
        while self.document().can_undo().is_some() {
            self.press_with_control(Key::KeyZ);
        }
    }

    fn reads_the_story_back(&mut self) -> StoryFile {
        self.editor.bench.asks.push(Ask::Save);
        self.frame(&[]);
        self.frame(&[]);

        <StoryFile as OwnFile>::read(&self.folder.join("game").join(TALK)).expect("a story")
    }
}

fn answered(id: &str) -> Way {
    Way::Answered(Id::new(id).expect("an id"))
}

fn nowhere(boxed: Rect) -> Pos2 {
    boxed.right_top() + vec2(GAP, 0.0)
}

#[test]
fn a_talk_with_a_question_and_a_condition_is_made_with_the_pointer_and_undone_to_nothing() {
    let Some(mut driven) = Driven::with_a_story("story-pointer") else {
        return;
    };

    let before = driven.told_story().clone();

    driven.click_what_is_told(ADDS_A_NODE);
    driven.click_what_is_told("Talk, Said");

    assert_eq!(driven.told_story().begins, Some(id("talk")));
    assert_eq!(driven.document().can_undo(), Some("add a node to a story"));

    driven.writes_with_the_pointer("Words of line 1", "Halt.");
    driven.click_what_is_told(ADDS_A_LINE);
    driven.writes_with_the_pointer("Words of line 2", "Who goes there?");

    let from = driven.way_out_of("talk", 0);
    let to = nowhere(driven.box_of("talk"));

    driven.drag(from, to);
    driven.frame(&[]);
    driven.click_what_is_told("Question, Said");

    assert_eq!(
        driven.leads_on("talk", &Way::Then).as_deref(),
        Some("question")
    );

    driven.writes_with_the_pointer("Words of the question", "What do you want?");
    driven.writes_with_the_pointer("Words of answer 1", "To come in.");
    driven.click_what_is_told(ADDS_AN_ANSWER);
    driven.writes_with_the_pointer("Words of answer 2", "A coin for you.");
    driven.writes_with_the_pointer("Condition of answer 2", "coins >= 1");

    let Does::Question { answers, .. } = &driven.told_node("question").does else {
        panic!("it is a question");
    };

    assert_eq!(answers.len(), 2);
    assert_eq!(answers[1].when, "coins >= 1");

    let [first, second] = [0, 1].map(|at| answered(answers[at].id.as_str()));

    driven.click_what_is_told(FITS);
    driven.frame(&[]);

    let from = driven.way_out_of("question", 1);
    let to = driven.box_of("talk").center_bottom() + vec2(0.0, GAP);

    driven.drag(from, to);
    driven.frame(&[]);
    driven.click_what_is_told("Turn, Where it goes");

    assert_eq!(driven.leads_on("question", &second).as_deref(), Some("if"));

    driven.click_what_is_told(FITS);
    driven.frame(&[]);

    let from = driven.way_out_of("question", 0);
    let back = driven.box_of("talk").center_top() + vec2(0.0, 12.0);

    driven.drag(from, back);
    driven.frame(&[]);

    assert_eq!(driven.leads_on("question", &first).as_deref(), Some("talk"));
    assert_eq!(driven.document().can_undo(), Some("join nodes"));

    let story = driven.told_story().clone();

    assert_eq!(driven.reads_the_story_back(), story);

    driven.undoes_everything();

    assert_eq!(driven.told_story(), &before);
}

#[test]
fn a_talk_with_a_question_and_a_condition_is_made_by_keys_alone_and_undone_to_nothing() {
    let Some(mut driven) = Driven::with_a_story("story-keys") else {
        return;
    };

    let before = driven.told_story().clone();

    driven.tabs_to(NODES_OF_A_STORY);
    driven.adds_by_keys("talk");

    assert!(driven.editor.bench.storying.is_worked_in);

    driven.adds_by_keys("question");

    assert_eq!(
        driven.leads_on("talk", &Way::Then).as_deref(),
        Some("question")
    );

    driven.adds_by_keys("turn");

    let Does::Question { answers, .. } = &driven.told_node("question").does else {
        panic!("it is a question");
    };
    let first = answered(answers[0].id.as_str());

    assert_eq!(driven.leads_on("question", &first).as_deref(), Some("if"));

    driven.writes_by_keys("Condition", "coins >= 1");
    driven.picks_by_keys("Where it holds, it goes on to", "talk, ");

    assert_eq!(driven.leads_on("if", &Way::Then).as_deref(), Some("talk"));

    driven.tabs_to("if, ");
    driven.press(Key::ArrowLeft);
    driven.writes_by_keys("Words of answer 1", "A coin for you.");
    driven.writes_by_keys("Condition of answer 1", "coins >= 1");

    let Does::Question { answers, .. } = &driven.told_node("question").does else {
        panic!("it is a question");
    };

    assert_eq!(
        [&*answers[0].says, &*answers[0].when],
        ["A coin for you.", "coins >= 1"]
    );

    let story = driven.told_story().clone();

    assert_eq!(driven.reads_the_story_back(), story);

    driven.undoes_everything();

    assert_eq!(driven.told_story(), &before);
}

#[test]
fn a_person_called_anew_is_followed_by_every_story_that_has_them_speak_in_one_deed() {
    let Some(mut driven) = Driven::with_a_story("story-people") else {
        return;
    };

    driven.click_what_is_told(SHOWS_THE_SIDEBAR);
    driven.click_what_is_told(MAKES_A_CAST);
    driven.click_what_is_told(ADDS_A_PERSON);
    driven.writes_with_the_pointer("Name that is shown", "Mira");
    driven.click_what_is_told(ADDS_A_MOOD);
    driven.writes_with_the_pointer("Name of the mood mood", "glad");

    let cast = driven.told_story().cast.clone();

    assert!(!cast.is_empty());

    driven.click_what_is_told(ADDS_A_NODE);
    driven.click_what_is_told("Talk, Said");
    driven.asks_of("Speaker of line 1", Action::Click);
    driven.asks_of("Mira", Action::Click);
    driven.asks_of("Mood of line 1", Action::Click);
    driven.asks_of("Glad", Action::Click);

    let first = |driven: &Driven| {
        let Does::Talk { lines, .. } = &driven.told_node("talk").does else {
            panic!("it is a talk");
        };
        let spoken = &lines[0].spoken;

        (spoken.who.clone(), spoken.mood.clone())
    };

    assert_eq!(first(&driven), (Some(id("person")), "glad".to_owned()));

    driven
        .editor
        .bench
        .calls_a_person(&cast, &id("person"), "mira");

    assert_eq!(first(&driven).0, Some(id("mira")));
    assert_eq!(driven.editor.bench.storying.person, Some(id("mira")));

    driven
        .editor
        .bench
        .calls_a_mood(&cast, (&id("mira"), &id("glad")), "calm");

    assert_eq!(first(&driven).1, "calm");
    assert_eq!(driven.document().can_undo(), Some("rename a mood"));

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    let people = &driven.document().cast(&cast).expect("a cast").people;

    assert!(people.contains_key(&id("person")) && people.len() == 1);
    assert_eq!(first(&driven), (Some(id("person")), "glad".to_owned()));
}

#[test]
fn a_variable_of_a_story_leads_to_the_nodes_that_read_and_set_it() {
    let Some(mut driven) = Driven::with_a_story("story-variables") else {
        return;
    };

    driven.stands_among_the_story_with("turn");
    driven.writes_with_the_pointer("Condition", "coins >= 1");
    driven.stands_among_the_story_with("set");
    driven.writes_with_the_pointer("Variable it sets", "coins");

    driven.click_what_is_told(SHOWS_THE_SIDEBAR);
    driven.click_what_is_told("Variable coins, read by if, set by set");

    assert_eq!(
        driven.editor.bench.storying.picked.chosen,
        BTreeSet::from([id("if"), id("set")])
    );
}

#[test]
fn every_stop_of_a_story_has_a_name() {
    let Some(mut driven) = Driven::with_a_story("story-stops") else {
        return;
    };

    driven.stops_only_at_what_has_a_name("a story with nothing in it");
    driven.stands_among_the_story_with("question");
    driven.stops_only_at_what_has_a_name("a question");
    driven.adds_by_keys("talk");
    driven.stops_only_at_what_has_a_name("a talk");
}
