mod about;
mod answered;
#[cfg(test)]
pub mod tests;
mod verbs;

use std::{
    any::Any,
    collections::BTreeMap,
    error, mem,
    sync::Arc,
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use rhai::{CallFnOptions, Dynamic, EvalAltResult, FnAccess, Position};

pub use self::{
    about::{About, Kind, LONGEST_TEXT_GIVEN, Misdescribed, Row, Ungiven, Whose},
    answered::are_for_tools_alone,
    verbs::VERBS_OF_TOOLS,
};
use crate::{
    error::{Error, Result, Where},
    outline::Outline,
    own_tools::answered::is_answered_by,
    running::{Program, Scripts, Tools},
    said::Said,
    tongue::{given, said},
    verb::{Refusal, Verb},
    verbs::Dice,
};

const BEGUN: &str = include_str!("own_tools/begun.rhai");
const CALLED_AS_BEGUN: &str = "\"Ring\"";
const SAYS_WHAT_IT_IS: &str = "tool";
const RUNS: &str = "runs";
const MOST_OPERATIONS_TO_SAY_WHAT_IT_IS: u64 = 50_000;
const MOST_OPERATIONS_OF_A_RUN: u64 = 2_000_000;
pub const LONGEST_RUN: Duration = Duration::from_secs(2);
pub const MOST_IN_A_LIST_OF_A_TOOL: usize = 100_000;
const LONGEST_TEXT_OF_A_RUN: usize = 1 << 22;
pub const MOST_LINES_OF_A_RUN: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Chosen,
    Pick(Vec<String>),
    Every,
    EveryWith {
        part: String,
    },
    IsThere {
        id: String,
    },
    NameOf {
        id: String,
    },
    ParentOf {
        id: String,
    },
    ChildrenOf {
        id: String,
    },
    Part {
        id: Option<String>,
        part: String,
    },
    Standing {
        id: String,
    },
    FreeId {
        like: String,
    },
    TableOf {
        file: String,
    },
    SetDown {
        ids: Vec<String>,
    },
    Change {
        does: &'static str,
        with: BTreeMap<String, Said>,
    },
}

pub struct Thrown(String);

pub trait Edits: Any + Send {
    fn does(&mut self, asked: Asked) -> std::result::Result<Said, Thrown>;
    fn prints(&mut self, line: &str);
    fn warns(&mut self, line: &str);
    fn is_stopped(&self) -> bool;
}

#[derive(Default)]
struct Work {
    edits: Option<Box<dyn Edits>>,
    dice: Dice,
    printed: usize,
    ends: Option<Instant>,
    asked_last_at: Option<Position>,
    refused: Option<String>,
}

enum Ended {
    By(Refusal),
    ByARefusedChange,
}

type Working = Arc<Mutex<Work>>;

pub struct OwnTool {
    tools: Tools,
    working: Working,
    program: Program,
    described_at: Where,
    begins: Where,
    pub about: About,
}

impl Thrown {
    pub fn by(error: &dyn error::Error) -> Self {
        let mut said = error.to_string();
        let mut cause = error.source();

        while let Some(because) = cause {
            said.push_str(", because ");
            said.push_str(&because.to_string());
            cause = because.source();
        }

        Self(said)
    }
}

impl Work {
    fn is_ended_by(&self) -> Option<Ended> {
        if self.refused.is_some() {
            return Some(Ended::ByARefusedChange);
        }

        if self.edits.as_ref().is_some_and(|edits| edits.is_stopped()) {
            return Some(Ended::By(Refusal::WasStopped));
        }

        self.ends
            .is_some_and(|ends| Instant::now() >= ends)
            .then_some(Ended::By(Refusal::RanTooLong {
                most: LONGEST_RUN.as_secs(),
            }))
    }

    fn edits(&mut self) -> std::result::Result<&mut Box<dyn Edits>, Refusal> {
        self.edits.as_mut().ok_or(Refusal::NothingIsEdited)
    }
}

pub fn a_tool_begun(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|letter| !letter.is_control() && !matches!(letter, '"' | '\\'))
        .collect();

    BEGUN.replacen(CALLED_AS_BEGUN, &format!("\"{name}\""), 1)
}

pub fn is_of_a_tool(verb: &Verb) -> bool {
    VERBS_OF_TOOLS
        .iter()
        .any(|known| known.name == verb.name && verbs::is_only_for_a_tool(known.name))
}

fn is_ended_within(source: &EvalAltResult) -> bool {
    matches!(
        source,
        EvalAltResult::ErrorTerminated(..) | EvalAltResult::ErrorTooManyOperations(..)
    )
}

fn ended_for_good(by: Dynamic, at: Position) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorTerminated(by, at))
}

fn as_thrown(by: Dynamic, at: Position) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(by, at))
}

fn where_it_begins(text: &str, function: &str) -> Where {
    Outline::of(text)
        .functions()
        .find(|written| written.name == function)
        .map_or_else(Where::default, |written| Where {
            line: text[..written.span.start].matches('\n').count() + 1,
            column: 1,
        })
}

impl OwnTool {
    pub fn read(file: &str, texts: &BTreeMap<String, String>) -> Result<Self> {
        let mut tools = Tools::knowing(&[]);
        let working = Working::default();

        tools
            .engine
            .set_max_operations(MOST_OPERATIONS_TO_SAY_WHAT_IT_IS);
        is_answered_by(&mut tools.engine, &working);

        let mut scripts = Scripts::default();

        for (name, text) in texts {
            scripts.is_written(&tools, name, text)?;
        }

        let program = scripts.put_together_by(&tools, file)?;
        let text = texts.get(file).map_or("", String::as_str);
        let begins = where_it_begins(text, SAYS_WHAT_IT_IS);

        let misdescribed = |at: Where, source: Misdescribed| Error::NoTool {
            file: file.to_owned(),
            at,
            source: Box::new(source),
        };
        let has = |name: &str, takes: usize| {
            program.functions_of(file).any(|function| {
                function.name == name
                    && function.params.len() == takes
                    && function.access == FnAccess::Public
            })
        };

        if !has(SAYS_WHAT_IT_IS, 0) {
            return Err(misdescribed(begins, Misdescribed::SaysNothing));
        }

        if !has(RUNS, 1) {
            let begins = where_it_begins(text, RUNS);

            return Err(misdescribed(begins, Misdescribed::RunsNothing));
        }

        let told = Self::calls(&tools, &program, (SAYS_WHAT_IT_IS, begins), ())?;
        let about = said(&told)
            .ok_or(Misdescribed::NoTable)
            .and_then(About::read)
            .map_err(|source| misdescribed(begins, source))?;

        tools
            .engine
            .set_max_operations(MOST_OPERATIONS_OF_A_RUN)
            .set_max_string_size(LONGEST_TEXT_OF_A_RUN)
            .set_max_array_size(MOST_IN_A_LIST_OF_A_TOOL);

        Ok(Self {
            tools,
            working,
            program,
            described_at: begins,
            begins: where_it_begins(text, RUNS),
            about,
        })
    }

    pub const fn described_at(&self) -> Where {
        self.described_at
    }

    fn calls(
        tools: &Tools,
        program: &Program,
        (function, begins): (&str, Where),
        with: impl rhai::FuncArgs,
    ) -> Result<Dynamic> {
        let mut scope = program.keeps().clone();
        let options = CallFnOptions::new().eval_ast(false).rewind_scope(true);

        tools
            .engine
            .call_fn_with_options::<Dynamic>(options, &mut scope, program.tree(), function, with)
            .map_err(|mut source| {
                if source.position().is_none() {
                    source.set_position(begins.into());
                }

                program.went_wrong(None, source)
            })
    }

    pub fn file(&self) -> &str {
        self.program.file()
    }

    pub fn runs<E: Edits>(&self, with: BTreeMap<String, Said>, edits: E) -> (Result<()>, E) {
        *self.working.lock() = Work {
            edits: Some(Box::new(edits)),
            ends: Some(Instant::now() + LONGEST_RUN),
            ..Work::default()
        };

        let went = Self::calls(
            &self.tools,
            &self.program,
            (RUNS, self.begins),
            (given(Said::Table(with)),),
        );
        let work = mem::take(&mut *self.working.lock());

        let went = self.with_where_it_was(went, &work);
        let edits: Box<dyn Any> = work
            .edits
            .expect("what edits is given back by whoever takes it");
        let edits = edits
            .downcast::<E>()
            .expect("what edits is of the kind it was given as");

        (went, *edits)
    }

    fn with_where_it_was(&self, went: Result<Dynamic>, work: &Work) -> Result<()> {
        let at = work
            .asked_last_at
            .filter(|_| !self.program.uses_others())
            .unwrap_or_else(|| self.begins.into());

        match (went, &work.refused) {
            (Err(Error::WentWrong { source, .. }), _) if is_ended_within(&source) => {
                let ended = match &work.refused {
                    Some(refused) => as_thrown(refused.clone().into(), at),

                    None => match *source.unwrap_inner() {
                        EvalAltResult::ErrorTerminated(ref by, _) => as_thrown(by.clone(), at),

                        _ => {
                            let mut source = source;

                            source.set_position(at);
                            source
                        }
                    },
                };

                Err(self.program.went_wrong(None, ended))
            }

            (Ok(_), Some(refused)) => Err(self
                .program
                .went_wrong(None, as_thrown(refused.clone().into(), at))),

            (went, _) => went.map(|_| ()),
        }
    }
}
