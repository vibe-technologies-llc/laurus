mod cast;
mod edited;
mod faults;
mod fields;
mod merged;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use toml::Table;

pub use self::{
    cast::{CastFile, MOST_MOODS, MOST_PEOPLE, Person},
    edited::{NotTold, Way, renaming},
    faults::Fault,
    fields::{LONGEST_NAME, LONGEST_WORDS},
};
use self::{
    faults::faults_of,
    fields::{Fields, Misspelt, id_put, named, text_put},
};
use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    id::Id,
    nodes::Misread,
    value::{Step, Value},
};

const KIND: &str = "story";
const STEPS: &[Step] = &[];

const CAST: &str = "cast";
const BEGINS: &str = "begins";
const NODES: &str = "nodes";
const IS: &str = "is";
const X: &str = "x";
const Y: &str = "y";
const TO: &str = "to";
const OTHERWISE: &str = "otherwise";
const LINES: &str = "lines";
const ANSWERS: &str = "answers";
const WHO: &str = "who";
const KEY: &str = "key";
const SAYS: &str = "says";
const VOICE: &str = "voice";
const MOOD: &str = "mood";
const SECONDS: &str = "seconds";
const GOES_ON: &str = "goes_on";
const ID: &str = "id";
const WHEN: &str = "when";
const ONCE: &str = "once";
const LOCKED: &str = "locked";
const WAYS: &str = "ways";
const WEIGHT: &str = "weight";
const NAME: &str = "name";
const VALUE: &str = "value";
const BY: &str = "by";
const WORD: &str = "word";
const CUTSCENE: &str = "cutscene";
const FILE: &str = "file";

const TALK: &str = "talk";
const QUESTION: &str = "question";
const IF: &str = "if";
const SET: &str = "set";
const TOLD: &str = "told";
const STAGED: &str = "staged";
const JUMP: &str = "jump";
const CHANCE: &str = "chance";

pub const MOST_NODES: usize = 1024;
pub const MOST_LINES: usize = 64;
pub const MOST_ANSWERS: usize = 12;
pub const MOST_WAYS: usize = 12;
pub const HEAVIEST_WAY: f64 = 1e6;
pub const USUAL_WEIGHT: f64 = 1.0;
pub const LONGEST_LINE: f64 = 600.0;
pub const SHORTEST_LINE: f64 = 0.1;
pub const FARTHEST_ON_THE_CANVAS: f64 = 1e6;
const MOST_A_VARIABLE: f64 = 1e9;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoryFile {
    pub cast: String,
    pub begins: Option<Id>,
    pub nodes: BTreeMap<Id, Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub x: f64,
    pub y: f64,
    pub does: Does,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Talk {
        lines: Vec<Line>,
        to: Option<Id>,
    },
    Question {
        asks: Spoken,
        answers: Vec<Answer>,
        to: Option<Id>,
    },
    If {
        when: String,
        to: Option<Id>,
        otherwise: Option<Id>,
    },
    Set {
        name: String,
        sets: Sets,
        to: Option<Id>,
    },
    Told {
        word: String,
        to: Option<Id>,
    },
    Staged {
        cutscene: Option<Id>,
        to: Option<Id>,
    },
    Jump {
        file: String,
    },
    Chance {
        ways: Vec<Branch>,
        to: Option<Id>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spoken {
    pub who: Option<Id>,
    pub key: String,
    pub says: String,
    pub voice: String,
    pub mood: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub spoken: Spoken,
    pub seconds: Option<f64>,
    pub goes_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub id: Id,
    pub key: String,
    pub says: String,
    pub when: String,
    pub locked: Option<Why>,
    pub once: bool,
    pub to: Option<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Why {
    pub key: String,
    pub says: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub id: Id,
    pub weight: Option<f64>,
    pub when: String,
    pub to: Option<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sets {
    To(Value),
    By(f64),
}

impl Sets {
    pub fn after(&self, was: Option<f64>) -> Value {
        match self {
            Self::To(value) => value.clone(),
            Self::By(by) => Value::Number(was.unwrap_or_default() + by),
        }
    }
}

fn within(what: &str, at: usize) -> impl Fn(Misspelt) -> Misspelt {
    let nth = at + 1;
    let what = what.to_owned();

    move |(field, why)| (format!("{field} of {what} {nth}"), why)
}

impl Spoken {
    pub fn is_nothing(&self) -> bool {
        self.key.is_empty() && self.says.is_empty() && self.voice.is_empty()
    }

    fn read(fields: &mut Fields) -> std::result::Result<Self, Misspelt> {
        Ok(Self {
            who: fields.id(WHO)?,
            key: fields.name(KEY)?,
            says: fields.words(SAYS)?,
            voice: fields.name(VOICE)?,
            mood: fields.name(MOOD)?,
        })
    }

    fn put(&self, table: &mut Table) {
        id_put(table, WHO, self.who.as_ref());
        text_put(table, KEY, &self.key);
        text_put(table, SAYS, &self.says);
        text_put(table, VOICE, &self.voice);
        text_put(table, MOOD, &self.mood);
    }
}

impl Line {
    fn read(written: toml::Value) -> std::result::Result<Self, Misspelt> {
        let mut fields = Fields::read(written).map_err(|why| (LINES.to_owned(), why))?;

        let line = Self {
            spoken: Spoken::read(&mut fields)?,
            seconds: fields.number(SECONDS, [SHORTEST_LINE, LONGEST_LINE])?,
            goes_on: fields.flag(GOES_ON)?,
        };

        fields.say_no_more()?;

        Ok(line)
    }

    fn table(&self) -> Table {
        let mut table = Table::new();

        self.spoken.put(&mut table);

        if let Some(seconds) = self.seconds {
            table.insert(SECONDS.to_owned(), seconds.into());
        }

        if self.goes_on {
            table.insert(GOES_ON.to_owned(), true.into());
        }

        table
    }
}

impl Answer {
    fn read(written: toml::Value) -> std::result::Result<Self, Misspelt> {
        let mut fields = Fields::read(written).map_err(|why| (ANSWERS.to_owned(), why))?;

        let answer = Self {
            id: fields
                .id(ID)?
                .ok_or_else(|| (ID.to_owned(), Misread::IsNoName))?,
            key: fields.name(KEY)?,
            says: fields.words(SAYS)?,
            when: fields.words(WHEN)?,
            locked: fields
                .take(LOCKED)
                .map(Why::read)
                .transpose()
                .map_err(|(field, why)| (format!("{field} of {LOCKED}"), why))?,
            once: fields.flag(ONCE)?,
            to: fields.id(TO)?,
        };

        fields.say_no_more()?;

        Ok(answer)
    }

    fn table(&self) -> Table {
        let mut table = Table::new();

        id_put(&mut table, ID, Some(&self.id));
        text_put(&mut table, KEY, &self.key);
        text_put(&mut table, SAYS, &self.says);
        text_put(&mut table, WHEN, &self.when);

        if let Some(why) = &self.locked {
            table.insert(LOCKED.to_owned(), why.table().into());
        }

        if self.once {
            table.insert(ONCE.to_owned(), true.into());
        }

        id_put(&mut table, TO, self.to.as_ref());

        table
    }
}

impl Why {
    pub const fn is_nothing(&self) -> bool {
        self.key.is_empty() && self.says.is_empty()
    }

    fn read(written: toml::Value) -> std::result::Result<Self, Misspelt> {
        let mut fields = Fields::read(written).map_err(|why| (LOCKED.to_owned(), why))?;

        let why = Self {
            key: fields.name(KEY)?,
            says: fields.words(SAYS)?,
        };

        fields.say_no_more()?;

        Ok(why)
    }

    fn table(&self) -> Table {
        let mut table = Table::new();

        text_put(&mut table, KEY, &self.key);
        text_put(&mut table, SAYS, &self.says);

        table
    }
}

impl Branch {
    pub fn weighs(&self) -> f64 {
        self.weight.unwrap_or(USUAL_WEIGHT)
    }

    fn read(written: toml::Value) -> std::result::Result<Self, Misspelt> {
        let mut fields = Fields::read(written).map_err(|why| (WAYS.to_owned(), why))?;

        let branch = Self {
            id: fields
                .id(ID)?
                .ok_or_else(|| (ID.to_owned(), Misread::IsNoName))?,
            weight: fields.number(WEIGHT, [-HEAVIEST_WAY, HEAVIEST_WAY])?,
            when: fields.words(WHEN)?,
            to: fields.id(TO)?,
        };

        fields.say_no_more()?;

        Ok(branch)
    }

    fn table(&self) -> Table {
        let mut table = Table::new();

        id_put(&mut table, ID, Some(&self.id));

        if let Some(weight) = self.weight {
            table.insert(WEIGHT.to_owned(), weight.into());
        }

        text_put(&mut table, WHEN, &self.when);
        id_put(&mut table, TO, self.to.as_ref());

        table
    }
}

impl Sets {
    fn read(fields: &mut Fields) -> std::result::Result<Self, Misspelt> {
        let range = [-MOST_A_VARIABLE, MOST_A_VARIABLE];

        let by = fields.number(BY, range)?;
        let value = match fields.take(VALUE) {
            None => None,
            Some(toml::Value::Boolean(flag)) => Some(Value::Flag(flag)),

            Some(toml::Value::String(text)) if text.len() <= LONGEST_NAME => {
                Some(Value::Text(text))
            }

            Some(toml::Value::String(_)) => {
                return Err((VALUE.to_owned(), Misread::IsTooLong));
            }

            Some(written) => Fields::of(Table::from_iter([(VALUE.to_owned(), written)]))
                .number(VALUE, range)?
                .map(Value::Number),
        };

        match (value, by) {
            (Some(_), Some(_)) => Err((BY.to_owned(), Misread::IsTakenAlready)),
            (Some(value), None) => Ok(Self::To(value)),
            (None, Some(by)) => Ok(Self::By(by)),
            (None, None) => Ok(Self::To(Value::Flag(true))),
        }
    }

    fn put(&self, table: &mut Table) {
        match self {
            Self::To(value) => table.insert(VALUE.to_owned(), value.said()),
            Self::By(by) => table.insert(BY.to_owned(), (*by).into()),
        };
    }
}

fn answers_read(fields: &mut Fields) -> std::result::Result<Vec<Answer>, Misspelt> {
    let mut had = BTreeSet::new();
    let mut answers = Vec::new();

    for (at, written) in fields.list(ANSWERS, MOST_ANSWERS)?.into_iter().enumerate() {
        let answer = Answer::read(written).map_err(within("answer", at))?;

        if !had.insert(answer.id.clone()) {
            return Err(within("answer", at)((
                ID.to_owned(),
                Misread::IsTakenAlready,
            )));
        }

        answers.push(answer);
    }

    Ok(answers)
}

fn ways_read(fields: &mut Fields) -> std::result::Result<Vec<Branch>, Misspelt> {
    let mut had = BTreeSet::new();
    let mut ways = Vec::new();

    for (at, written) in fields.list(WAYS, MOST_WAYS)?.into_iter().enumerate() {
        let way = Branch::read(written).map_err(within("way", at))?;

        if !had.insert(way.id.clone()) {
            return Err(within("way", at)((ID.to_owned(), Misread::IsTakenAlready)));
        }

        ways.push(way);
    }

    Ok(ways)
}

impl Does {
    pub const fn called(&self) -> &'static str {
        match self {
            Self::Talk { .. } => TALK,
            Self::Question { .. } => QUESTION,
            Self::If { .. } => IF,
            Self::Set { .. } => SET,
            Self::Told { .. } => TOLD,
            Self::Staged { .. } => STAGED,
            Self::Jump { .. } => JUMP,
            Self::Chance { .. } => CHANCE,
        }
    }

    pub fn leads_to(&self) -> Vec<&Id> {
        match self {
            Self::Talk { to, .. }
            | Self::Set { to, .. }
            | Self::Told { to, .. }
            | Self::Staged { to, .. } => to.iter().collect(),

            Self::Question { answers, to, .. } => answers
                .iter()
                .filter_map(|answer| answer.to.as_ref())
                .chain(to)
                .collect(),

            Self::If { to, otherwise, .. } => to.iter().chain(otherwise).collect(),

            Self::Chance { ways, to } => ways
                .iter()
                .filter_map(|way| way.to.as_ref())
                .chain(to)
                .collect(),

            Self::Jump { .. } => Vec::new(),
        }
    }

    fn read(fields: &mut Fields) -> std::result::Result<Self, Misspelt> {
        let is = fields.name(IS)?;

        Ok(match is.as_str() {
            TALK => Self::Talk {
                lines: fields
                    .list(LINES, MOST_LINES)?
                    .into_iter()
                    .enumerate()
                    .map(|(at, line)| Line::read(line).map_err(within("line", at)))
                    .collect::<std::result::Result<_, _>>()?,
                to: fields.id(TO)?,
            },

            QUESTION => Self::Question {
                asks: Spoken::read(fields)?,
                answers: answers_read(fields)?,
                to: fields.id(TO)?,
            },

            IF => Self::If {
                when: fields.words(WHEN)?,
                to: fields.id(TO)?,
                otherwise: fields.id(OTHERWISE)?,
            },

            SET => Self::Set {
                name: fields.name(NAME)?,
                sets: Sets::read(fields)?,
                to: fields.id(TO)?,
            },

            TOLD => Self::Told {
                word: fields.name(WORD)?,
                to: fields.id(TO)?,
            },

            STAGED => Self::Staged {
                cutscene: fields.entity(CUTSCENE)?,
                to: fields.id(TO)?,
            },

            JUMP => Self::Jump {
                file: fields.name(FILE)?,
            },

            CHANCE => Self::Chance {
                ways: ways_read(fields)?,
                to: fields.id(TO)?,
            },

            _ => return Err((IS.to_owned(), Misread::IsNoSort)),
        })
    }

    fn put(&self, table: &mut Table) {
        table.insert(IS.to_owned(), self.called().into());

        match self {
            Self::Talk { lines, to } => {
                if !lines.is_empty() {
                    let lines: Vec<Table> = lines.iter().map(Line::table).collect();

                    table.insert(LINES.to_owned(), lines.into());
                }

                id_put(table, TO, to.as_ref());
            }

            Self::Question { asks, answers, to } => {
                asks.put(table);

                if !answers.is_empty() {
                    let answers: Vec<Table> = answers.iter().map(Answer::table).collect();

                    table.insert(ANSWERS.to_owned(), answers.into());
                }

                id_put(table, TO, to.as_ref());
            }

            Self::If {
                when,
                to,
                otherwise,
            } => {
                text_put(table, WHEN, when);
                id_put(table, TO, to.as_ref());
                id_put(table, OTHERWISE, otherwise.as_ref());
            }

            Self::Set { name, sets, to } => {
                text_put(table, NAME, name);
                sets.put(table);
                id_put(table, TO, to.as_ref());
            }

            Self::Told { word, to } => {
                text_put(table, WORD, word);
                id_put(table, TO, to.as_ref());
            }

            Self::Staged { cutscene, to } => {
                id_put(table, CUTSCENE, cutscene.as_ref());
                id_put(table, TO, to.as_ref());
            }

            Self::Jump { file } => text_put(table, FILE, file),

            Self::Chance { ways, to } => {
                if !ways.is_empty() {
                    let ways: Vec<Table> = ways.iter().map(Branch::table).collect();

                    table.insert(WAYS.to_owned(), ways.into());
                }

                id_put(table, TO, to.as_ref());
            }
        }
    }

    pub fn spoken_mut(&mut self) -> Vec<&mut Spoken> {
        match self {
            Self::Talk { lines, .. } => lines.iter_mut().map(|line| &mut line.spoken).collect(),
            Self::Question { asks, .. } => vec![asks],
            _ => Vec::new(),
        }
    }

    pub fn spoken(&self) -> Vec<&Spoken> {
        match self {
            Self::Talk { lines, .. } => lines.iter().map(|line| &line.spoken).collect(),
            Self::Question { asks, .. } => vec![asks],
            _ => Vec::new(),
        }
    }

    pub fn conditions(&self) -> Vec<&str> {
        match self {
            Self::If { when, .. } => vec![when],

            Self::Question { answers, .. } => {
                answers.iter().map(|answer| answer.when.as_str()).collect()
            }

            Self::Chance { ways, .. } => ways.iter().map(|way| way.when.as_str()).collect(),

            _ => Vec::new(),
        }
    }

    pub fn keys(&self) -> Vec<&str> {
        let answers = match self {
            Self::Question { answers, .. } => answers.as_slice(),
            _ => &[],
        };

        self.spoken()
            .into_iter()
            .map(|spoken| spoken.key.as_str())
            .chain(answers.iter().map(|answer| answer.key.as_str()))
            .chain(
                answers
                    .iter()
                    .filter_map(|answer| answer.locked.as_ref())
                    .map(|why| why.key.as_str()),
            )
            .filter(|key| !key.is_empty())
            .collect()
    }
}

impl Node {
    pub const fn at(x: f64, y: f64, does: Does) -> Self {
        Self { x, y, does }
    }

    fn read(written: toml::Value) -> std::result::Result<Self, Misspelt> {
        let range = [-FARTHEST_ON_THE_CANVAS, FARTHEST_ON_THE_CANVAS];
        let mut fields = Fields::read(written).map_err(|why| (IS.to_owned(), why))?;

        let node = Self {
            does: Does::read(&mut fields)?,
            x: fields.number(X, range)?.unwrap_or_default(),
            y: fields.number(Y, range)?.unwrap_or_default(),
        };

        fields.say_no_more()?;

        Ok(node)
    }

    fn table(&self) -> Table {
        let mut table =
            Table::from_iter([(X.to_owned(), self.x.into()), (Y.to_owned(), self.y.into())]);

        self.does.put(&mut table);

        table
    }
}

impl StoryFile {
    pub fn is_one(beginning: &str) -> bool {
        is_headed_as(beginning, KIND)
    }

    pub fn read(text: &str) -> Result<Self> {
        let of_the_file = |(field, why)| Error::FileSaysWrong {
            kind: KIND,
            field,
            why,
        };
        let mut fields = Fields::of(undated(text, KIND, STEPS)?);

        let cast = fields.name(CAST).map_err(of_the_file)?;
        let begins = fields.id(BEGINS).map_err(of_the_file)?;
        let written = fields.table(NODES, MOST_NODES).map_err(of_the_file)?;

        fields.say_no_more().map_err(of_the_file)?;

        let nodes = written
            .into_iter()
            .map(|(id, written)| {
                let of_the_node = |(field, why)| Error::NodeSaysWrong {
                    node: id.clone(),
                    field,
                    why,
                };

                let node = Node::read(written).map_err(of_the_node)?;
                let id = named(&id).map_err(|why| of_the_node((id.clone(), why)))?;

                Ok((id, node))
            })
            .collect::<Result<_>>()?;

        Ok(Self {
            cast,
            begins,
            nodes,
        })
    }

    pub fn written(&self) -> String {
        let mut says = Table::new();

        text_put(&mut says, CAST, &self.cast);
        id_put(&mut says, BEGINS, self.begins.as_ref());

        if !self.nodes.is_empty() {
            let nodes: Table = self
                .nodes
                .iter()
                .map(|(id, node)| (id.to_string(), node.table().into()))
                .collect();

            says.insert(NODES.to_owned(), nodes.into());
        }

        format!("{}{says}", headed(KIND, STEPS))
    }

    pub fn faults(&self) -> Vec<Fault> {
        faults_of(self)
    }

    pub fn voices(&self) -> impl Iterator<Item = &str> {
        self.nodes
            .values()
            .flat_map(|node| node.does.spoken())
            .map(|spoken| spoken.voice.as_str())
            .filter(|voice| !voice.is_empty())
    }

    pub fn given_once(&self) -> BTreeSet<Id> {
        self.nodes
            .values()
            .filter_map(|node| match &node.does {
                Does::Question { answers, .. } => Some(answers),
                _ => None,
            })
            .flatten()
            .filter(|answer| answer.once)
            .map(|answer| answer.id.clone())
            .collect()
    }

    pub fn jumps_to(&self) -> impl Iterator<Item = &str> {
        self.nodes.values().filter_map(|node| match &node.does {
            Does::Jump { file } if !file.is_empty() => Some(file.as_str()),
            _ => None,
        })
    }

    pub fn files(&self) -> BTreeSet<String> {
        Some(self.cast.as_str())
            .into_iter()
            .filter(|cast| !cast.is_empty())
            .chain(self.voices())
            .chain(self.jumps_to())
            .map(str::to_owned)
            .collect()
    }

    pub fn renamed(&self, called: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let mut renamed = self.clone();
        let is_called = |file: &mut String| {
            if let Some(called) = called(file).filter(|_| !file.is_empty()) {
                *file = called;
            }
        };

        is_called(&mut renamed.cast);

        for node in renamed.nodes.values_mut() {
            if let Does::Jump { file } = &mut node.does {
                is_called(file);
            }

            for spoken in node.does.spoken_mut() {
                is_called(&mut spoken.voice);
            }
        }

        (renamed != *self).then_some(renamed)
    }
}
