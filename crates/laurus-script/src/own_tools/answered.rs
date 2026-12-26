use std::any::TypeId;

use rhai::{Dynamic, Engine, EvalAltResult, Position};

use super::{
    Asked, Ended, MOST_IN_A_LIST_OF_A_TOOL, MOST_LINES_OF_A_RUN, Thrown, VERBS_OF_TOOLS, Work,
    Working, ended_for_good, verbs::is_only_for_a_tool,
};
use crate::{
    said::Said,
    tongue::{given, refused, said},
    verb::{Gives, Refusal, Takes, Verb},
    verbs::Dice,
};

const OPERATIONS_BETWEEN_LOOKS_AT_THE_CLOCK: u64 = 512;
const ENTITIES: &str = "entities";
const PART: &str = "part";
const PARTS: &str = "parts";
const SEED: &str = "seed";
const RANDOM: &str = "random";
const WARNS: &str = "warns";

type Answer = Result<Dynamic, Box<EvalAltResult>>;

struct Told<'a> {
    verb: &'a Verb,
    said: Vec<Said>,
}

pub fn are_for_tools_alone(engine: &mut Engine) {
    for verb in VERBS_OF_TOOLS
        .iter()
        .filter(|verb| is_only_for_a_tool(verb.name))
    {
        engine.register_raw_fn(verb.name, taken_by(verb), |_, _| {
            Answer::Err(refused(Refusal::ForAToolAlone))
        });
    }
}

fn taken_by(verb: &Verb) -> Vec<TypeId> {
    vec![TypeId::of::<Dynamic>(); verb.takes.len()]
}

fn list_of(said: &Said) -> Vec<Said> {
    match said {
        Said::List(all) => all.clone(),
        one => vec![one.clone()],
    }
}

impl Told<'_> {
    fn text(&self, at: usize) -> String {
        match self.said.get(at) {
            Some(Said::Text(text)) => text.clone(),
            _ => String::new(),
        }
    }

    fn texts(&self, at: usize) -> Vec<String> {
        self.said
            .get(at)
            .map(list_of)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|said| match said {
                Said::Text(text) => Some(text),
                _ => None,
            })
            .collect()
    }

    fn change(&self, does: &'static str, with: &[&'static str]) -> Asked {
        let mut table = std::collections::BTreeMap::new();

        for (name, said) in with.iter().zip(&self.said) {
            let said = match *name {
                ENTITIES => Said::List(list_of(said)),
                _ => said.clone(),
            };

            table.insert((*name).to_owned(), said);
        }

        Asked::Change { does, with: table }
    }

    fn change_as_told(&self, does: &'static str, of: Option<usize>) -> Asked {
        let mut table = match self.said.last() {
            Some(Said::Table(table)) => table.clone(),
            _ => std::collections::BTreeMap::new(),
        };

        if let Some(at) = of {
            table.insert(
                ENTITIES.to_owned(),
                Said::List(self.said.get(at).map(list_of).unwrap_or_default()),
            );
        }

        Asked::Change { does, with: table }
    }

    fn is_of_none(&self) -> bool {
        self.verb
            .takes
            .iter()
            .zip(&self.said)
            .any(|((_, takes), said)| {
                *takes == Takes::Ids && matches!(said, Said::List(all) if all.is_empty())
            })
    }

    fn asks(&self) -> Asked {
        match self.verb.name {
            "chosen" => Asked::Chosen,
            "pick" => Asked::Pick(self.texts(0)),
            "every_entity" => Asked::Every,
            "every_entity_with" => Asked::EveryWith { part: self.text(0) },
            "is_there" => Asked::IsThere { id: self.text(0) },
            "name_of" => Asked::NameOf { id: self.text(0) },
            "parent_of" => Asked::ParentOf { id: self.text(0) },
            "children_of" => Asked::ChildrenOf { id: self.text(0) },

            "read_part" => Asked::Part {
                id: Some(self.text(0)),
                part: self.text(1),
            },

            "read_whole" => Asked::Part {
                id: None,
                part: self.text(0),
            },

            "standing" => Asked::Standing { id: self.text(0) },
            "free_id" => Asked::FreeId { like: self.text(0) },
            "table_of" => Asked::TableOf { file: self.text(0) },
            "set_down" => Asked::SetDown { ids: self.texts(0) },
            "set_parts" => self.change("set", &[ENTITIES, PARTS]),
            "set_whole" => self.change("set", &[PARTS]),
            "take_part" => self.change("remove_part", &[ENTITIES, PART]),
            "take_from_whole" => self.change("remove_part", &[PART]),
            "add" => self.change_as_told("add", None),
            "place_prefab" => self.change_as_told("place", None),
            "duplicate" => self.change("duplicate", &[ENTITIES]),
            "hang" => self.change_as_told("hang", Some(0)),
            "rename" => self.change_as_told("rename", Some(0)),
            "take_back" => self.change("take_back", &[ENTITIES]),
            "write_in" => self.change("write_in", &[ENTITIES]),
            "part_from_prefab" => self.change("part_from_prefab", &[ENTITIES]),
            _ => self.change("delete", &[ENTITIES]),
        }
    }

    fn given_back(&self, said: Said) -> Said {
        match (self.verb.gives, said) {
            (Gives::Text, Said::List(all)) => all.into_iter().next().unwrap_or_default(),
            (Gives::Nothing, _) => Said::Nothing,
            (_, said) => said,
        }
    }
}

fn told<'a>(verb: &'a Verb, args: &[&mut Dynamic]) -> Result<Told<'a>, Refusal> {
    let said = args
        .iter()
        .zip(verb.takes)
        .map(|(arg, (what, takes))| {
            said(arg)
                .filter(|said| takes.is_given(said))
                .ok_or(Refusal::OfAnotherKind {
                    what,
                    takes: *takes,
                })
        })
        .collect::<Result<_, _>>()?;

    Ok(Told { verb, said })
}

fn is_too_long(said: &Said) -> bool {
    matches!(said, Said::List(all) if all.len() > MOST_IN_A_LIST_OF_A_TOOL)
}

impl Ended {
    fn word(&self) -> Dynamic {
        match self {
            Self::By(refusal) => refusal.to_string().into(),
            Self::ByARefusedChange => Dynamic::UNIT,
        }
    }
}

impl Work {
    fn answers(&mut self, told: &Told<'_>) -> Answer {
        if let Some(ended) = self.is_ended_by() {
            return Err(ended_for_good(ended.word(), Position::NONE));
        }

        if told.verb.name == WARNS {
            self.edits().map_err(refused)?;
            self.warns(&told.text(0));

            return Ok(Dynamic::UNIT);
        }

        let edits = self.edits().map_err(refused)?;

        if told.is_of_none() {
            return Ok(given(match told.verb.gives {
                Gives::List(_) => Said::List(Vec::new()),
                _ => Said::Nothing,
            }));
        }

        let asked = told.asks();
        let is_a_change = matches!(asked, Asked::Change { .. } | Asked::SetDown { .. });

        let answer = match edits.does(asked) {
            Ok(answer) => answer,

            Err(Thrown(words)) => {
                if is_a_change {
                    self.refused = Some(words.clone());
                }

                return Err(Box::new(EvalAltResult::ErrorRuntime(
                    words.into(),
                    Position::NONE,
                )));
            }
        };

        if is_too_long(&answer) {
            return Err(refused(Refusal::TooMany {
                what: "ids in one list",
                most: MOST_IN_A_LIST_OF_A_TOOL,
            }));
        }

        let answer = told.given_back(answer);

        if told.verb.gives.holds(&answer) {
            Ok(given(answer))
        } else {
            Err(refused(Refusal::GaveOtherwise {
                verb: told.verb.name,
                gives: told.verb.gives,
            }))
        }
    }

    fn draws(&mut self) -> Result<f64, Refusal> {
        self.edits()?;

        Ok(self.dice.cast())
    }

    fn prints(&mut self, line: &str) {
        if self.printed == MOST_LINES_OF_A_RUN || self.refused.is_some() {
            return;
        }

        if let Some(edits) = &mut self.edits {
            self.printed += 1;
            edits.prints(line);
        }
    }

    fn warns(&mut self, line: &str) {
        if self.printed == MOST_LINES_OF_A_RUN || self.refused.is_some() {
            return;
        }

        if let Some(edits) = &mut self.edits {
            self.printed += 1;
            edits.warns(line);
        }
    }
}

fn number(what: &'static str, given: &Dynamic) -> Result<f64, Refusal> {
    match said(given) {
        Some(Said::Count(count)) => Ok(count as f64),
        Some(Said::Number(number)) if number.is_finite() => Ok(number),
        _ => Err(Refusal::OfAnotherKind {
            what,
            takes: Takes::Number,
        }),
    }
}

fn chance_is_known(engine: &mut Engine, working: &Working) {
    let [seeds, draws, draws_between] = [(); 3].map(|()| working.clone());

    engine
        .register_fn(SEED, move |with: Dynamic| {
            let with = number("number", &with).map_err(refused)?;
            let mut work = seeds.lock();

            work.edits().map_err(refused)?;
            work.dice = Dice(with.to_bits());

            Ok::<_, Box<EvalAltResult>>(())
        })
        .register_fn(RANDOM, move || draws.lock().draws().map_err(refused))
        .register_fn(RANDOM, move |least: Dynamic, most: Dynamic| {
            let (least, most) = (
                number("least", &least).map_err(refused)?,
                number("most", &most).map_err(refused)?,
            );
            let share = draws_between.lock().draws().map_err(refused)?;

            Ok::<_, Box<EvalAltResult>>(least + (most - least) * share)
        });
}

pub fn is_answered_by(engine: &mut Engine, working: &Working) {
    for verb in VERBS_OF_TOOLS.iter().filter(|verb| verb.name != SEED) {
        let working = working.clone();

        engine.register_raw_fn(verb.name, taken_by(verb), move |context, args| {
            let told = told(verb, args).map_err(refused)?;
            let mut work = working.lock();

            work.asked_last_at = Some(context.call_position());
            work.answers(&told)
        });
    }

    chance_is_known(engine, working);

    let [printing, watching] = [(); 2].map(|()| working.clone());

    engine
        .on_print(move |line| printing.lock().prints(line))
        .on_progress(move |operations| {
            if !operations.is_multiple_of(OPERATIONS_BETWEEN_LOOKS_AT_THE_CLOCK) {
                return None;
            }

            watching.lock().is_ended_by().map(|ended| ended.word())
        });
}
