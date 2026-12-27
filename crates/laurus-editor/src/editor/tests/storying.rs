use std::{collections::BTreeSet, fs};

use egui::{Pos2, Rect, accesskit::Action, pos2, vec2};
use laurus_platform::{Event, Key, Scroll};
use laurus_runtime::{Cutscene, Story};
use laurus_scene::{
    Id, StoryFile, Written,
    nodes::{A_SOCKET, HEAD},
    story::{Answer, Branch, Does, Node, Way},
};

use super::{Driven, aloud::one_that_starts, id, moved, timeline::a_wave};
use crate::{
    bench::Ask,
    document::{Among, OwnFile},
    panels::{
        canvas::FITS,
        story::{
            ADDS_A_NODE, LINES_SHOWN, NODES_OF_A_STORY, SHOWS_IT_OVER_THE_SCENE, SHOWS_THE_SIDEBAR,
            WIDE,
            people::ADDS_A_MOOD,
            side::{ADDS_A_LINE, ADDS_A_WAY, ADDS_AN_ANSWER, MAKES_A_CAST},
            sidebar::ADDS_A_PERSON,
            trying::{
                GOES_ON, PLAYS_IT_FROM_HERE, STOPS_TRYING, TRIES, TRIES_AGAIN,
                said_of_what_happened,
            },
            voiced::{STOPS_THE_VOICE, plays_the_voice_of},
            worded::KEEPS_ITS_WORDS,
        },
        timeline::GOES_BACK,
    },
    storying::InATable,
};

const TALK: &str = "stories/story.toml";
const GAP: f32 = 40.0;
const MOST_STOPS: usize = 300;
const MOST_SCROLLS: usize = 40;
const LOWEST_IN_SIGHT: f32 = 560.0;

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

    fn middle_of_what_is_told(&mut self, starts: &str) -> Pos2 {
        let told = self.reads();
        let (_, node) = one_that_starts(&told, starts);
        let bounds = node.bounds().expect("bounds");

        pos2(
            (bounds.x0 + bounds.x1) as f32 * 0.5,
            (bounds.y0 + bounds.y1) as f32 * 0.5,
        )
    }

    fn click_what_is_told(&mut self, starts: &str) {
        let at = self.middle_of_what_is_told(starts);

        self.click(at);
        self.frame(&[]);
    }

    fn scrolls_the_sidebar_until_in_sight(&mut self, starts: &str) {
        for _ in 0..MOST_SCROLLS {
            let at = self.middle_of_what_is_told(starts);

            if at.y <= LOWEST_IN_SIGHT {
                return;
            }

            self.frame(&[
                moved(pos2(at.x, LOWEST_IN_SIGHT * 0.5)),
                Event::Scrolled(Scroll {
                    notches_down: 3.0,
                    ..Scroll::default()
                }),
            ]);
            self.settles();
        }
    }

    fn writes_with_the_pointer(&mut self, named: &str, text: &str) {
        self.scrolls_the_sidebar_until_in_sight(named);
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

    fn stands_at_when_tried(&self) -> Option<String> {
        let tried = self.editor.bench.storying.tried.as_ref()?;

        tried.stand.node.as_ref().map(ToString::to_string)
    }

    fn went(&self) -> Vec<String> {
        let tried = self.editor.bench.storying.tried.as_ref();

        tried
            .into_iter()
            .flat_map(|tried| &tried.went)
            .map(said_of_what_happened)
            .collect()
    }

    fn plays_the_talk_in_the_game(&mut self, first: &Way) {
        let plays = Story {
            file: TALK.to_owned(),
            ..Story::default()
        };

        self.editor
            .bench
            .document
            .as_mut()
            .expect("a document")
            .add("speaks", Written::default().with(&plays), &Among::ByItsId);
        self.click_what_is_told("question, ");
        self.frame(&[]);
        self.click_what_is_told(PLAYS_IT_FROM_HERE);
        self.until("it is asked", |driven| {
            let story = driven.stage.story_played_in(&id("speaks"));

            story.is_some_and(|story| {
                story.node == "question" && story.offered().map(answered).eq([first.clone()])
            })
        });

        self.editor.bench.asks.push(Ask::Stop);
        self.frame(&[]);
        self.frame(&[]);

        assert!(!self.editor.bench.plays);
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

    driven.plays_the_talk_in_the_game(&first);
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

    driven.asks_of(TRIES, Action::Click);
    driven.writes_by_keys("Value of coins", "0");
    driven.tabs_to(GOES_ON);
    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(driven.stands_at_when_tried(), None);
    assert_eq!(
        driven.went().last().map(String::as_str),
        Some("ended"),
        "the only answer wants a coin"
    );

    driven.writes_by_keys("Value of coins", "2");
    driven.tabs_to(TRIES_AGAIN);
    driven.press(Key::Space);
    driven.tabs_to(GOES_ON);
    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(driven.stands_at_when_tried().as_deref(), Some("question"));
    assert_eq!(driven.stands_on(), "A coin for you.");

    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(driven.stands_at_when_tried().as_deref(), Some("talk"));
    assert_eq!(
        driven.went(),
        [
            "came to talk",
            "came to question",
            "came to if",
            "came to talk"
        ]
    );

    driven.tabs_to(STOPS_TRYING);
    driven.press(Key::Space);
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
    driven.writes_with_the_pointer("Name of the person", "Mira");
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
    driven.asks_of(TRIES, Action::Click);
    driven.stops_only_at_what_has_a_name("a talk tried by hand");
}

#[test]
fn words_are_kept_in_a_table_and_said_in_two_languages_from_the_pane() {
    let Some(mut driven) = Driven::with_a_story("story-languages") else {
        return;
    };
    let first = |driven: &Driven| {
        let Does::Talk { lines, .. } = &driven.told_node("talk").does else {
            panic!("it is a talk");
        };
        let spoken = &lines[0].spoken;

        [spoken.key.clone(), spoken.says.clone()]
    };
    let table = |driven: &Driven, language: &str| {
        let path = driven
            .folder
            .join("game/words")
            .join(language)
            .with_extension("toml");

        fs::read_to_string(path).expect("a table")
    };

    driven.stands_among_the_story_with("talk");
    driven.writes_by_keys("Words of line 1", "Halt!");
    driven.click_what_is_told(KEEPS_ITS_WORDS);

    assert_eq!(first(&driven), ["story.talk.1", ""]);
    assert!(table(&driven, "en").contains("Halt!"));

    driven.picks_by_keys("Say line 1 in another language", "Polish");
    driven.writes_by_keys("Words of line 1 in Polish", "Stój!");
    driven.writes_by_keys("Words of line 1 in English", "Stop!");

    assert!(table(&driven, "pl").contains("Stój!"));
    assert!(table(&driven, "en").contains("Stop!"));

    driven.until("both are read", |driven| {
        let bench = &driven.editor.bench;

        bench.speaking.written.is_empty()
            && ["en", "pl"].map(|language| bench.is_said_in(language, "story.talk.1"))
                == ["Stop!", "Stój!"].map(|says| InATable::Plain(says.to_owned()))
    });

    driven.press_with_control(Key::KeyZ);

    assert_eq!(first(&driven), ["", "Halt!"]);
    assert!(table(&driven, "pl").contains("Stój!"));
}

#[test]
fn the_line_that_is_chosen_is_shown_over_the_scene_as_the_game_would() {
    let Some(mut driven) = Driven::with_a_story("story-seen") else {
        return;
    };

    driven.stands_among_the_story_with("question");
    driven.adds_by_keys("talk");
    driven.click_what_is_told(ADDS_A_LINE);

    let seen = |driven: &Driven| {
        let seen = driven.editor.bench.is_seen_of_the_story().expect("a line");

        (seen.node.clone(), seen.line, seen.offered().count())
    };

    assert_eq!(seen(&driven), ("talk".to_owned(), 1, 0));

    driven.click_what_is_told("question, ");

    assert_eq!(seen(&driven), ("question".to_owned(), 0, 1));

    let was_shown = driven.editor.panels.story.shows_a_line();

    driven.click_what_is_told(SHOWS_IT_OVER_THE_SCENE);

    assert_eq!(driven.editor.panels.story.shows_a_line(), !was_shown);
}

#[test]
fn a_node_that_plays_a_cutscene_opens_it_in_the_timeline_and_comes_back() {
    let Some(mut driven) = Driven::with_a_story("story-stages") else {
        return;
    };

    let arrival = Written::default().with(&Cutscene::default());

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a document")
        .add("arrival", arrival, &Among::ByItsId);

    driven.stands_among_the_story_with("cutscene");
    driven.picks_by_keys("Cutscene", "arrival");

    let staged = driven.editor.bench.storying.picked.foremost.clone();
    let named = format!("{}, ", staged.as_ref().expect("a node"));

    driven.tabs_to(&named);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, Some(id("arrival")));
    assert!(driven.editor.panels.timeline.is_shown);

    driven.click_what_is_told(GOES_BACK);
    driven.frame(&[]);

    assert!(driven.editor.panels.story.is_shown);
    assert_eq!(driven.editor.bench.storying.picked.foremost, staged);
}

#[test]
fn the_voice_of_a_line_is_drawn_heard_until_it_ends_and_said_where_the_story_is_tried() {
    let Some(mut driven) = Driven::with_a_story("story-voiced") else {
        return;
    };
    let voice = driven.folder.join("game/halt.wav");

    fs::write(voice, a_wave(1)).expect("a voice");
    driven.stands_among_the_story_with("talk");
    driven.writes_by_keys("Voice of line 1", "halt.wav");

    let lasts = |driven: &Driven| {
        driven
            .editor
            .bench
            .recording_of_the_voice("halt.wav")
            .map(|recording| recording.lasts)
    };
    let heard = |driven: &Driven| {
        driven
            .editor
            .bench
            .is_heard_of_the_story()
            .map(|(story, seconds)| (story.node.clone(), seconds))
    };

    driven.until("the voice is read", |driven| lasts(driven).is_some());

    assert_eq!(lasts(&driven), Some(1.0));
    assert_eq!(heard(&driven), None);

    driven.tabs_to(&plays_the_voice_of("line 1"));
    driven.press(Key::Enter);

    let (node, begun) = heard(&driven).expect("it is heard");

    for _ in 0..10 {
        driven.frame(&[]);
    }

    let later = heard(&driven).expect("it is heard still").1;

    assert_eq!(node, "talk");
    assert!(later > begun, "{begun} {later}");

    driven.click_what_is_told(STOPS_THE_VOICE);

    assert_eq!(heard(&driven), None);

    driven.click_what_is_told(&plays_the_voice_of("line 1"));

    assert!(heard(&driven).is_some());

    driven.until("it is over", |driven| heard(driven).is_none());
    driven.click_what_is_told(TRIES);
    driven.frame(&[]);

    assert_eq!(heard(&driven).expect("it is said").0, "talk");

    driven.click_what_is_told(STOPS_TRYING);

    assert_eq!(heard(&driven), None);
}

fn ways_of(driven: &Driven) -> Vec<Branch> {
    let Does::Chance { ways, .. } = &driven.told_node("chance").does else {
        panic!("it is a chance");
    };

    ways.clone()
}

fn answers_of(driven: &Driven) -> Vec<Answer> {
    let Does::Question { answers, .. } = &driven.told_node("question").does else {
        panic!("it is a question");
    };

    answers.clone()
}

fn chanced(id: &str) -> Way {
    Way::Chanced(Id::new(id).expect("an id"))
}

#[test]
fn a_chance_is_added_wired_weighted_moved_and_cut_with_the_pointer_and_undone_to_nothing() {
    let Some(mut driven) = Driven::with_a_story("story-chance-pointer") else {
        return;
    };

    let before = driven.told_story().clone();

    driven.click_what_is_told(ADDS_A_NODE);
    driven.types("Chance");
    driven.frame(&[]);
    driven.click_what_is_told("Chance, Where it goes");

    assert_eq!(ways_of(&driven).len(), 2);

    let from = driven.way_out_of("chance", 0);
    let to = nowhere(driven.box_of("chance"));

    driven.drag(from, to);
    driven.frame(&[]);
    driven.click_what_is_told("Talk, Said");

    assert_eq!(
        driven.leads_on("chance", &chanced("way")).as_deref(),
        Some("talk")
    );

    driven.click_what_is_told("chance, ");
    driven.writes_with_the_pointer("Weight of way 1", "3");
    driven.writes_with_the_pointer("Condition of way 2", "rich");
    driven.click_what_is_told(ADDS_A_WAY);
    driven.click_what_is_told("Move way 2 up");

    let ways = ways_of(&driven);

    assert_eq!(
        ways.iter().map(|way| way.id.as_str()).collect::<Vec<_>>(),
        ["way-2", "way", "way-3"]
    );
    assert_eq!(ways[0].when, "rich");
    assert_eq!(ways[1].weight, Some(3.0));

    driven.click_what_is_told("Delete way 3");

    assert_eq!(ways_of(&driven).len(), 2);

    let story = driven.told_story().clone();

    assert_eq!(driven.reads_the_story_back(), story);

    driven.undoes_everything();

    assert_eq!(driven.told_story(), &before);
}

#[test]
fn a_chance_and_an_answer_locked_and_given_once_are_made_by_keys_and_tried() {
    let Some(mut driven) = Driven::with_a_story("story-locked-keys") else {
        return;
    };

    let before = driven.told_story().clone();

    driven.tabs_to(NODES_OF_A_STORY);
    driven.adds_by_keys("question");
    driven.writes_by_keys("Words of answer 1", "Ask.");
    driven.picks_by_keys("What answer 1 is when", "Shown, not to be chosen");
    driven.writes_by_keys("Words of why of answer 1", "You have asked.");
    driven.tabs_to("Answer 1 is given once");
    driven.press(Key::Space);
    driven.frame(&[]);

    let answers = answers_of(&driven);

    assert!(answers[0].once);
    assert_eq!(
        answers[0].locked.as_ref().map(|why| &*why.says),
        Some("You have asked.")
    );

    driven.stands_among_the_story_with("chance");

    assert_eq!(ways_of(&driven).len(), 2);

    driven.writes_by_keys("Condition of way 2", "rich");
    driven.writes_by_keys("Weight of way 1", "2");
    driven.tabs_to("Delete way 2");
    driven.press(Key::Space);
    driven.frame(&[]);
    driven.tabs_to(ADDS_A_WAY);
    driven.press(Key::Space);
    driven.frame(&[]);
    driven.tabs_to("Move way 2 up");
    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(ways_of(&driven).len(), 2);
    assert_eq!(ways_of(&driven)[1].weight, Some(2.0));

    driven.picks_by_keys("Where way 1 leads", "question, ");
    driven.asks_of(TRIES, Action::Click);
    driven.tabs_to("Ask.");
    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(driven.went()[..2], ["came to question", "came to chance"]);
    assert!(
        driven.went().iter().any(|said| said.starts_with("took ")),
        "{:?}",
        driven.went()
    );

    driven.tabs_to(STOPS_TRYING);
    driven.press(Key::Space);
    driven.undoes_everything();

    assert_eq!(driven.told_story(), &before);
}
