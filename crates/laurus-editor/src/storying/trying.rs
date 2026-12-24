use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
    time::Duration,
};

use laurus_runtime::{
    AsksOfAStory, Condition, StoryComes, StoryHands, StoryStand, Values, a_story_goes_on,
    seconds_to_read,
};
use laurus_scene::{
    Id, StoryFile, Value,
    story::{Does, Line, Sets},
};

use crate::{
    bench::{Ask, Bench},
    document::TimesChanged,
    speaking::Speaking,
    timing::cutscenes,
};

const MOST_REMEMBERED: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub enum Happened {
    CameTo(Id),
    WentInto(String),
    Set { name: String, to: Value },
    Told(String),
    Staged(Id),
    WentRound,
    Ended,
}

#[derive(Default)]
pub struct Tried {
    pub stand: StoryStand,
    pub given: BTreeMap<String, Value>,
    pub went: VecDeque<Happened>,
    pub staged: Option<Id>,
    pub has_ended: bool,
    pub follows: bool,
    begun_at: Option<Id>,
    begun_in: String,
    begun_with: BTreeMap<String, Value>,
    asks: AsksOfAStory,
    held: Held,
}

#[derive(Default)]
struct Held {
    changed: Option<TimesChanged>,
    stories: BTreeMap<String, Arc<StoryFile>>,
    cutscenes: BTreeSet<Id>,
}

struct Known<'a>(&'a BTreeMap<String, Value>);

struct ByHand<'a> {
    held: &'a Held,
    speaking: &'a Speaking,
    given: &'a mut BTreeMap<String, Value>,
    went: &'a mut VecDeque<Happened>,
    staged: &'a mut Option<Id>,
}

pub fn as_a_number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => *number,
        Value::Flag(flag) => f64::from(u8::from(*flag)),
        Value::Text(text) => f64::from(u8::from(!text.is_empty())),
        _ => 0.0,
    }
}

fn remembers(went: &mut VecDeque<Happened>, happened: Happened) {
    if went.len() == MOST_REMEMBERED {
        went.pop_front();
    }

    went.push_back(happened);
}

impl Values for Known<'_> {
    fn number(&self, name: &str) -> f32 {
        self.0.get(name).map_or(0.0, as_a_number) as f32
    }

    fn is_set(&self, name: &str) -> bool {
        self.number(name) != 0.0
    }
}

impl StoryHands for ByHand<'_> {
    fn story(&mut self, file: &str) -> Option<Arc<StoryFile>> {
        self.held.stories.get(file).cloned()
    }

    fn comes_to(&mut self, node: &Id) {
        remembers(self.went, Happened::CameTo(node.clone()));
    }

    fn holds(&mut self, when: &str) -> bool {
        Condition::read(when).is_ok_and(|condition| condition.holds(&Known(self.given)))
    }

    fn sets(&mut self, name: &str, sets: &Sets) {
        if name.is_empty() {
            return;
        }

        let was = self.given.get(name).and_then(|value| match value {
            Value::Number(number) => Some(*number),
            _ => None,
        });
        let to = sets.after(was);

        self.given.insert(name.to_owned(), to.clone());
        remembers(
            self.went,
            Happened::Set {
                name: name.to_owned(),
                to,
            },
        );
    }

    fn tells(&mut self, word: &str) {
        remembers(self.went, Happened::Told(word.to_owned()));
    }

    fn lasts(&mut self, line: &Line) -> f64 {
        line.seconds.unwrap_or_else(|| {
            let said = self
                .speaking
                .says(&line.spoken.key, "")
                .says
                .filter(|_| line.spoken.says.is_empty() && !line.spoken.key.is_empty());

            seconds_to_read(said.as_ref().unwrap_or(&line.spoken.says))
        })
    }

    fn goes_on_by_itself(&mut self, line: &Line) -> bool {
        line.goes_on
    }

    fn stages(&mut self, cutscene: &Id) -> bool {
        let is_there = self.held.cutscenes.contains(cutscene);

        if is_there {
            *self.staged = Some(cutscene.clone());
            remembers(self.went, Happened::Staged(cutscene.clone()));
        }

        is_there
    }

    fn is_staged(&mut self, cutscene: &Id) -> bool {
        self.staged.as_ref() == Some(cutscene)
    }

    fn skips(&mut self, _: &Id) {
        *self.staged = None;
    }
}

impl Tried {
    fn begun(file: &str, node: Option<&Id>, given: BTreeMap<String, Value>) -> Self {
        Self {
            stand: StoryStand {
                file: file.to_owned(),
                node: node.cloned(),
                enters: true,
                ..StoryStand::default()
            },
            begun_at: node.cloned(),
            begun_in: file.to_owned(),
            begun_with: given.clone(),
            given,
            ..Self::default()
        }
    }

    pub fn asks(&mut self, asks: AsksOfAStory) {
        self.asks = asks;
    }

    pub fn is_given(&mut self, name: &str, value: Value) {
        self.begun_with.insert(name.to_owned(), value.clone());
        self.given.insert(name.to_owned(), value);
    }

    fn goes_on(&mut self, passed: Duration, speaking: &Speaking) {
        if self.has_ended {
            return;
        }

        let was_in = self.stand.file.clone();
        let mut went = VecDeque::new();

        let comes = a_story_goes_on(
            &mut self.stand,
            std::mem::take(&mut self.asks),
            passed.as_secs_f64(),
            &mut ByHand {
                held: &self.held,
                speaking,
                given: &mut self.given,
                went: &mut went,
                staged: &mut self.staged,
            },
        );

        for happened in went {
            remembers(&mut self.went, happened);
        }

        if self.stand.file != was_in {
            self.follows = true;
            remembers(&mut self.went, Happened::WentInto(self.stand.file.clone()));
        }

        match comes {
            StoryComes::Waits => {}

            StoryComes::GoesRound => {
                self.has_ended = true;
                remembers(&mut self.went, Happened::WentRound);
            }

            StoryComes::Ends => {
                self.has_ended = true;
                remembers(&mut self.went, Happened::Ended);
            }
        }
    }
}

fn leads_into(story: &StoryFile) -> impl Iterator<Item = &String> {
    story.nodes.values().filter_map(|node| match &node.does {
        Does::Jump { file } if !file.is_empty() => Some(file),
        _ => None,
    })
}

impl Bench {
    pub fn tries_the_story(&mut self, from: Option<&Id>) {
        let Some(file) = self.storying.open.clone() else {
            return;
        };
        let given = self
            .storying
            .tried
            .take()
            .map(|tried| tried.begun_with)
            .unwrap_or_default();

        self.storying.person = None;
        self.storying.playing = None;
        self.storying.tried = Some(Tried::begun(&file, from, given));
    }

    pub fn tries_the_story_again(&mut self) {
        let Some(tried) = &self.storying.tried else {
            return;
        };
        let (file, from) = (tried.begun_in.clone(), tried.begun_at.clone());

        if self.storying.open.as_deref() != Some(file.as_str()) {
            self.opens_a_story(&file);
        }

        self.tries_the_story(from.as_ref());
    }

    fn holds_what_is_tried(&mut self, file: &str) -> Held {
        let mut stories = BTreeMap::new();
        let mut left = vec![file.to_owned()];

        while let Some(file) = left.pop() {
            if stories.contains_key(&file) {
                continue;
            }

            let is_there = self
                .document
                .as_ref()
                .is_some_and(|document| document.story(&file).is_some());

            if !is_there
                && let Some(stands) = self.stands_of(&file)
                && let Some(document) = &mut self.document
            {
                let taken_in = document.takes_in_a_story(&stands);

                self.tried(taken_in);
            }

            let story = self
                .document
                .as_ref()
                .and_then(|document| document.story(&file));

            if let Some(story) = story {
                left.extend(leads_into(story).cloned());
                stories.insert(file, Arc::new(story.clone()));
            }
        }

        Held {
            changed: self
                .document
                .as_ref()
                .map(|document| document.times_changed()),
            cutscenes: self
                .document
                .iter()
                .flat_map(cutscenes)
                .map(|(id, _)| id.clone())
                .collect(),
            stories,
        }
    }

    pub fn goes_on_trying(&mut self, passed: Duration) {
        let Some(mut tried) = self.storying.tried.take() else {
            return;
        };
        let changed = self
            .document
            .as_ref()
            .map(|document| document.times_changed());

        if !tried.has_ended && tried.held.changed != changed {
            tried.held = self.holds_what_is_tried(&tried.begun_in.clone());
        }

        tried.goes_on(passed, &self.speaking);

        let elsewhere = std::mem::take(&mut tried.follows).then(|| tried.stand.file.clone());

        self.storying.tried = Some(tried);

        if let Some(file) = elsewhere {
            self.asks.push(Ask::OpenStory(file));
        }
    }
}
