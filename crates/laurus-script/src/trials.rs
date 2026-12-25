mod heard;
#[cfg(test)]
pub mod tests;
mod told;
mod verbs;

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::RangeInclusive,
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{entity::Entity, query::With, world::World};
use laurus_scene::Whole;
use parking_lot::Mutex;
use rhai::{CallFnOptions, Dynamic, FnAccess, Position};

pub use self::{heard::are_for_tests_alone, told::line_at, verbs::VERBS_OF_TESTS};
use crate::{
    error::{Error, Result, Where},
    outline::Outline,
    running::{Program, Scripts, Tools},
    said::Said,
    token::{ME, Sort, tokens_in},
    tongue::{Handle, said},
    trials::heard::is_heard_by,
    verb::{Refusal, Verb},
};

const MOST_OPERATIONS_OF_A_CASE: u64 = 5_000_000;
const A_FUNCTION_WITHOUT_A_NAME: &str = "anon$";
const SCENE: &str = "scene";
const SCREEN: &str = "screen";
const LONGEST: &str = "longest";
const BEFORE_EACH: &str = "before_each";
const DEFINES: &str = "fn";
const SCREEN_UNSAID: [u32; 2] = [1920, 1080];
const SIDES_OF_A_SCREEN: RangeInclusive<i64> = 64..=16_384;

pub trait Plays: Send {
    fn world(&mut self) -> &mut World;
    fn seconds(&self) -> f64;
    fn passes(&mut self, seconds: f64) -> std::result::Result<(), Refusal>;
    fn passes_a_frame_of(&mut self, seconds: f64) -> std::result::Result<f64, Refusal>;
    fn holds(&mut self, action: &str, asks: Asks) -> std::result::Result<(), Refusal>;
    fn on_screen(&mut self, asked: OnScreenAsked) -> std::result::Result<(), Refusal>;
    fn begins_tape(&mut self, tape: &str) -> std::result::Result<f64, Refusal>;
    fn joins(&mut self, network: Option<&str>) -> std::result::Result<Joiner, Refusal>;
    fn leaves(&mut self, who: Joiner) -> std::result::Result<(), Refusal>;
    fn turns_to(&mut self, who: Option<Joiner>) -> std::result::Result<Option<Joiner>, Refusal>;
    fn has_left(&self) -> bool;
    fn may_last(&mut self, seconds: f64) -> std::result::Result<(), Refusal>;
    fn begins_chance(&mut self, number: u64);
}

#[derive(Clone, Debug, PartialEq)]
pub enum OnScreenAsked {
    Clicks(Entity),
    Points([f64; 2]),
    Turns(f64),
    Drags { from: Entity, to: Entity },
    Writes(String),
    Strikes(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Joiner(pub usize);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asks {
    Pressed,
    LetGo,
    Leant([f32; 2]),
    Pushed([f32; 2]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Claimed {
    NotSo,
    Another {
        found: String,
        wanted: String,
    },
    TooFar {
        found: String,
        wanted: String,
        within: f64,
    },
    NeverSo {
        waited: f64,
    },
}

#[derive(Debug)]
pub struct Missed {
    pub file: String,
    pub at: Where,
    pub line: String,
    pub claimed: Claimed,
    pub seconds: f64,
}

#[derive(Debug)]
pub enum Outcome {
    Held,
    PassedOver(String),
    Missed(Missed),
    WentWrong { error: Error, seconds: f64 },
}

pub struct Tried {
    pub outcome: Outcome,
    pub printed: Vec<String>,
    pub is_before_the_case: bool,
}

enum Noted {
    Missed {
        claimed: Claimed,
        seconds: f64,
        at: Where,
    },
    PassedOver(String),
}

#[derive(Default)]
struct Playing {
    plays: Option<Box<dyn Plays>>,
    noted: Option<Noted>,
}

type Played = Arc<Mutex<Playing>>;

pub struct Trials {
    tools: Tools,
    playing: Played,
    program: Arc<Program>,
    file: String,
    texts: BTreeMap<String, String>,
    cases: Vec<Case>,
    before_each: Option<usize>,
}

pub fn is_of_a_test(verb: &Verb) -> bool {
    VERBS_OF_TESTS.iter().any(|known| known.name == verb.name)
}

fn whole_of(world: &mut World) -> Entity {
    world
        .query_filtered::<Entity, With<Whole>>()
        .iter(world)
        .next()
        .unwrap_or(Entity::PLACEHOLDER)
}

fn cases_in(text: &str, open: &BTreeSet<String>) -> Vec<Case> {
    Outline::of(text)
        .functions()
        .filter(|function| open.contains(&function.name))
        .map(|function| Case {
            name: function.name.clone(),
            line: line_of_byte(text, function.span.start),
        })
        .collect()
}

fn line_of_byte(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

fn where_of_byte(text: &str, at: usize) -> Where {
    let begins = text[..at].rfind('\n').map_or(0, |newline| newline + 1);

    Where {
        line: line_of_byte(text, at),
        column: text[begins..at].chars().count() + 1,
    }
}

fn where_before_each_is_called(text: &str) -> Option<Where> {
    let code: Vec<_> = tokens_in(text)
        .into_iter()
        .filter(|token| token.sort != Sort::Remark)
        .collect();
    let says = |at: usize| code.get(at).map(|token| &text[token.span.clone()]);

    (0..code.len())
        .find(|&at| {
            says(at) == Some(BEFORE_EACH)
                && says(at + 1).is_some_and(|next| next.starts_with('('))
                && at.checked_sub(1).and_then(says) != Some(DEFINES)
        })
        .map(|at| where_of_byte(text, code[at].span.start))
}

impl Trials {
    pub fn read(verbs: &[Verb], file: &str, texts: BTreeMap<String, String>) -> Result<Self> {
        let mut tools = Tools::knowing(verbs);
        let playing = Played::default();

        tools.engine.set_max_operations(MOST_OPERATIONS_OF_A_CASE);
        is_heard_by(&mut tools.engine, &tools.host, &playing);

        let mut scripts = Scripts::default();

        for (name, text) in &texts {
            scripts.is_written(&tools, name, text)?;
        }

        if let Some((in_file, at)) = texts
            .iter()
            .find_map(|(name, text)| where_before_each_is_called(text).map(|at| (name.clone(), at)))
        {
            return Err(Error::CallsBeforeEach { file: in_file, at });
        }

        let program = Arc::new(scripts.put_together_by(&tools, file)?);
        let is_before_each = |name: &str, takes: usize| name == BEFORE_EACH && takes == 0;
        let text_of_the_file = texts.get(file).map_or("", String::as_str);

        let before_each = program
            .functions_of(file)
            .any(|function| is_before_each(function.name, function.params.len()))
            .then(|| {
                Outline::of(text_of_the_file)
                    .functions()
                    .find(|function| function.name == BEFORE_EACH)
                    .map_or(1, |function| {
                        line_of_byte(text_of_the_file, function.span.start)
                    })
            });
        let open: BTreeSet<String> = program
            .functions_of(file)
            .filter(|function| {
                function.access == FnAccess::Public
                    && function.params.is_empty()
                    && !function.name.starts_with(A_FUNCTION_WITHOUT_A_NAME)
                    && function.name != BEFORE_EACH
            })
            .map(|function| function.name.to_owned())
            .collect();
        let cases = cases_in(texts.get(file).map_or("", String::as_str), &open);

        Ok(Self {
            tools,
            playing,
            program,
            file: file.to_owned(),
            texts,
            cases,
            before_each,
        })
    }

    pub fn longest(&self, most: Duration) -> Result<Option<Duration>> {
        let Some(held) = self.program.keeps().get(LONGEST) else {
            return Ok(None);
        };

        let seconds = match said(held) {
            Some(Said::Count(count)) => Some(count as f64),
            Some(Said::Number(number)) => Some(number),
            _ => None,
        };

        seconds
            .filter(|&seconds| seconds > 0.0 && seconds <= most.as_secs_f64())
            .map(|seconds| Some(Duration::from_secs_f64(seconds)))
            .ok_or_else(|| Error::NoSuchLongest {
                file: self.file.clone(),
                most: most.as_secs(),
            })
    }

    pub fn scene(&self) -> Option<String> {
        match said(self.program.keeps().get(SCENE)?) {
            Some(Said::Text(scene)) => Some(scene),
            _ => None,
        }
    }

    pub fn screen(&self) -> Result<[u32; 2]> {
        let Some(held) = self.program.keeps().get(SCREEN) else {
            return Ok(SCREEN_UNSAID);
        };
        let side = |said: &Said| match said {
            Said::Count(count) if SIDES_OF_A_SCREEN.contains(count) => u32::try_from(*count).ok(),
            _ => None,
        };

        let sides = match said(held) {
            Some(Said::List(sides)) => match sides.as_slice() {
                [across, down] => side(across).zip(side(down)),
                _ => None,
            },
            _ => None,
        };

        sides
            .map(|(across, down)| [across, down])
            .ok_or_else(|| Error::NoSuchScreen {
                file: self.file.clone(),
                least: *SIDES_OF_A_SCREEN.start(),
                most: *SIDES_OF_A_SCREEN.end(),
            })
    }

    pub fn cases(&self) -> &[Case] {
        &self.cases
    }

    pub fn line_of(&self, error: &Error) -> String {
        let text = self.texts.get(error.file()).map_or("", String::as_str);

        line_at(text, error.at())
    }

    fn begins(&self, function: &str) -> Position {
        let line = if function == BEFORE_EACH {
            self.before_each
        } else {
            self.cases
                .iter()
                .find(|known| known.name == function)
                .map(|known| known.line)
        };

        line.and_then(|line| u16::try_from(line).ok())
            .map_or(Position::NONE, |line| Position::new(line, 1))
    }

    pub fn tries(&self, case: &str, mut plays: Box<dyn Plays>) -> (Tried, Box<dyn Plays>) {
        let me = whole_of(plays.world());
        let mut scope = self.program.keeps().clone();

        scope.push(ME, Handle(me));

        {
            let mut host = self.tools.host.lock();

            host.change_places(plays.world());
            host.is_about(me);
            host.hears_what_is_printed();
        }

        *self.playing.lock() = Playing {
            plays: Some(plays),
            noted: None,
        };

        let mut calls = |name: &str| {
            self.tools
                .engine
                .call_fn_with_options::<Dynamic>(
                    CallFnOptions::new().eval_ast(false).rewind_scope(true),
                    &mut scope,
                    self.program.tree(),
                    name,
                    (),
                )
                .map_err(|source| (name.to_owned(), source))
        };

        let mut is_before_the_case = false;
        let mut outcome = Ok(Dynamic::UNIT);

        if self.before_each.is_some() {
            outcome = calls(BEFORE_EACH);
            is_before_the_case = outcome.is_err() || self.playing.lock().noted.is_some();
        }

        if !is_before_the_case {
            outcome = calls(case);
        }

        let Playing { plays, noted } = std::mem::take(&mut *self.playing.lock());
        let mut plays = plays.expect("what plays is given back by whoever takes it");
        let mut host = self.tools.host.lock();

        let printed = host.what_was_heard();

        host.change_places(plays.world());

        let seconds = plays.seconds();
        let went_wrong = outcome.err().map(|(function, mut source)| {
            if source.position().is_none() {
                source.set_position(self.begins(&function));
            }

            self.program.went_wrong(None, source)
        });

        let outcome = match (noted, went_wrong) {
            (
                Some(Noted::Missed {
                    claimed,
                    seconds,
                    at,
                }),
                went_wrong,
            ) => {
                let file = went_wrong
                    .filter(|error| error.at() == at)
                    .map_or_else(|| self.file.clone(), |error| error.file().to_owned());

                Outcome::Missed(Missed {
                    line: line_at(self.texts.get(&file).map_or("", String::as_str), at),
                    file,
                    at,
                    claimed,
                    seconds,
                })
            }

            (Some(Noted::PassedOver(why)), _) => {
                is_before_the_case = false;

                Outcome::PassedOver(why)
            }

            (None, Some(error)) => Outcome::WentWrong { error, seconds },
            (None, None) => Outcome::Held,
        };

        (
            Tried {
                outcome,
                printed,
                is_before_the_case,
            },
            plays,
        )
    }
}

impl Playing {
    fn plays(&mut self) -> std::result::Result<&mut Box<dyn Plays>, Refusal> {
        self.plays.as_mut().ok_or(Refusal::NothingIsPlayed)
    }
}
