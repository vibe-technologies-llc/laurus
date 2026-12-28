mod pattern;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
    path::{self as paths, Component, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use parking_lot::Mutex;
use toml::{Table, Value};

pub use self::pattern::{Pattern, Unnamed};
use crate::{
    error::{Error, Result},
    files,
    stored::{read_whole, write_whole},
};

pub const BROUGHT: &str = "brought.toml";
pub const QUIETEST_SILENCE: f64 = -140.0;
pub const LOUDEST_SILENCE: f64 = -6.0;
pub const SHORTEST_LOOP: f64 = 0.001;
pub const LONGEST_LOOP: f64 = 30.0;
pub const MOST_ACROSS: u32 = 16_384;
pub const SMALLEST_SCALE: f64 = 0.0001;
pub const LARGEST_SCALE: f64 = 10_000.0;
pub const FURTHEST_TURN: f64 = 360.0;
pub const FEWEST_CLIPS_A_SECOND: u32 = 1;
pub const MOST_CLIPS_A_SECOND: u32 = 240;
pub const MOST_LEFT_OUT: usize = 256;

const PROJECT: &str = "project.toml";
const KIND_KEY: &str = "laurus";
const KIND: &str = "brought";
const VERSION_KEY: &str = "version";
const FILES: &str = "files";
const NAMED: &str = "named";
const MOST_BYTES: u64 = 1 << 20;
const MOST_RULES: usize = 1024;

const STEPS: &[fn(Table) -> Table] = &[];

const SOUNDS: [&str; 5] = ["ogg", "opus", "wav", "flac", "mp3"];
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "dds", "ktx2"];
const MODELS: [&str; 4] = ["gltf", "glb", "obj", "fbx"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Mono,
    SilenceUnder,
    LoopsOver,
    MostAcross,
    TurnsGreen,
    AsNumbers,
    Packs,
    Scale,
    Turned,
    LeavesOut,
    ClipsASecond,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tailored {
    pub mono: Option<bool>,
    pub silence_under: Option<f64>,
    pub loops_over: Option<f64>,
    pub most_across: Option<u32>,
    pub turns_green: Option<bool>,
    pub as_numbers: Option<bool>,
    pub packs: Option<bool>,
    pub scale: Option<f64>,
    pub turned: Option<[f64; 3]>,
    pub leaves_out: Option<Vec<Pattern>>,
    pub clips_a_second: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub named: Option<Pattern>,
    pub says: Tailored,
    besides: Table,
}

#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub rules: Vec<Rule>,
    besides: Table,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Amiss {
    Unknown { key: String },
    NotRules,
    TooManyRules { most: usize },
    Unnamed { rule: usize },
    LeadsOut { rule: usize, named: String },
    TooLong { rule: usize },
    UnknownOfARule { rule: usize, key: String },
    OutOfRange { rule: usize, field: Field },
    SaysNothing { rule: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaidBy {
    pub file: PathBuf,
    pub says: Tailored,
}

#[derive(Default)]
pub struct Around {
    folders: BTreeMap<PathBuf, InAFolder>,
}

struct InAFolder {
    rules: Option<(PathBuf, Arc<Rules>)>,
    is_where_a_project_begins: bool,
}

type Told = (PathBuf, Option<SystemTime>);

static TOLD: Mutex<BTreeSet<Told>> = Mutex::new(BTreeSet::new());

fn extension_of(file: &Path) -> String {
    file.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn number(said: &Value) -> Option<f64> {
    match said {
        Value::Float(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

fn number_within(said: &Value, [least, most]: [f64; 2]) -> Option<f64> {
    number(said).filter(|number| (least..=most).contains(number))
}

fn undated(text: &str) -> Result<Table> {
    let mut table: Table = text.parse().map_err(|source| Error::NotRules {
        source: Box::new(source),
    })?;

    if table.remove(KIND_KEY).as_ref().and_then(Value::as_str) != Some(KIND) {
        return Err(Error::NotNamedAsRules);
    }

    let known = STEPS.len() as u32 + 1;
    let held = table
        .remove(VERSION_KEY)
        .as_ref()
        .and_then(Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version > 0)
        .ok_or(Error::NotNamedAsRules)?;

    if held > known {
        return Err(Error::RulesFromTheFuture { held, known });
    }

    Ok(STEPS
        .iter()
        .skip(held as usize - 1)
        .fold(table, |table, step| step(table)))
}

impl Field {
    pub const ALL: [Self; 11] = [
        Self::Mono,
        Self::SilenceUnder,
        Self::LoopsOver,
        Self::MostAcross,
        Self::TurnsGreen,
        Self::AsNumbers,
        Self::Packs,
        Self::Scale,
        Self::Turned,
        Self::LeavesOut,
        Self::ClipsASecond,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::SilenceUnder => "silence_under",
            Self::LoopsOver => "loops_over",
            Self::MostAcross => "most_across",
            Self::TurnsGreen => "turns_green",
            Self::AsNumbers => "as_numbers",
            Self::Packs => "packs",
            Self::Scale => "scale",
            Self::Turned => "turned",
            Self::LeavesOut => "leaves_out",
            Self::ClipsASecond => "clips_a_second",
        }
    }

    pub fn suits(self, file: &Path) -> bool {
        let extension = extension_of(file);

        match self {
            Self::Mono | Self::SilenceUnder | Self::LoopsOver => {
                SOUNDS.contains(&extension.as_str())
            }

            Self::MostAcross | Self::TurnsGreen | Self::AsNumbers | Self::Packs => {
                PICTURES.contains(&extension.as_str())
            }

            Self::Scale | Self::Turned | Self::LeavesOut | Self::ClipsASecond => {
                MODELS.contains(&extension.as_str())
            }
        }
    }

    fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field| field.key() == key)
    }
}

impl Tailored {
    pub const fn says(&self, field: Field) -> bool {
        match field {
            Field::Mono => self.mono.is_some(),
            Field::SilenceUnder => self.silence_under.is_some(),
            Field::LoopsOver => self.loops_over.is_some(),
            Field::MostAcross => self.most_across.is_some(),
            Field::TurnsGreen => self.turns_green.is_some(),
            Field::AsNumbers => self.as_numbers.is_some(),
            Field::Packs => self.packs.is_some(),
            Field::Scale => self.scale.is_some(),
            Field::Turned => self.turned.is_some(),
            Field::LeavesOut => self.leaves_out.is_some(),
            Field::ClipsASecond => self.clips_a_second.is_some(),
        }
    }

    pub fn fields(&self) -> impl Iterator<Item = Field> {
        Field::ALL.into_iter().filter(|field| self.says(*field))
    }

    pub fn says_nothing(&self) -> bool {
        self.fields().next().is_none()
    }

    #[must_use]
    pub fn or(self, farther: Self) -> Self {
        Self {
            mono: self.mono.or(farther.mono),
            silence_under: self.silence_under.or(farther.silence_under),
            loops_over: self.loops_over.or(farther.loops_over),
            most_across: self.most_across.or(farther.most_across),
            turns_green: self.turns_green.or(farther.turns_green),
            as_numbers: self.as_numbers.or(farther.as_numbers),
            packs: self.packs.or(farther.packs),
            scale: self.scale.or(farther.scale),
            turned: self.turned.or(farther.turned),
            leaves_out: self.leaves_out.or(farther.leaves_out),
            clips_a_second: self.clips_a_second.or(farther.clips_a_second),
        }
    }

    #[must_use]
    pub fn as_suits(self, file: &Path) -> Self {
        let is_heard = Field::Mono.suits(file);
        let is_seen = Field::MostAcross.suits(file);
        let is_shaped = Field::Scale.suits(file);

        Self {
            mono: self.mono.filter(|_| is_heard),
            silence_under: self.silence_under.filter(|_| is_heard),
            loops_over: self.loops_over.filter(|_| is_heard),
            most_across: self.most_across.filter(|_| is_seen),
            turns_green: self.turns_green.filter(|_| is_seen),
            as_numbers: self.as_numbers.filter(|_| is_seen),
            packs: self.packs.filter(|_| is_seen),
            scale: self.scale.filter(|_| is_shaped),
            turned: self.turned.filter(|_| is_shaped),
            leaves_out: self.leaves_out.filter(|_| is_shaped),
            clips_a_second: self.clips_a_second.filter(|_| is_shaped),
        }
    }

    #[must_use]
    pub fn taking_what_changed(self, before: Self, theirs: Self) -> Self {
        fn changed<T: PartialEq>(mine: T, before: &T, theirs: T) -> T {
            if mine == *before { theirs } else { mine }
        }

        Self {
            mono: changed(self.mono, &before.mono, theirs.mono),
            silence_under: changed(
                self.silence_under,
                &before.silence_under,
                theirs.silence_under,
            ),
            loops_over: changed(self.loops_over, &before.loops_over, theirs.loops_over),
            most_across: changed(self.most_across, &before.most_across, theirs.most_across),
            turns_green: changed(self.turns_green, &before.turns_green, theirs.turns_green),
            as_numbers: changed(self.as_numbers, &before.as_numbers, theirs.as_numbers),
            packs: changed(self.packs, &before.packs, theirs.packs),
            scale: changed(self.scale, &before.scale, theirs.scale),
            turned: changed(self.turned, &before.turned, theirs.turned),
            leaves_out: changed(self.leaves_out, &before.leaves_out, theirs.leaves_out),
            clips_a_second: changed(
                self.clips_a_second,
                &before.clips_a_second,
                theirs.clips_a_second,
            ),
        }
    }

    pub fn of(file: &Path) -> Self {
        Around::default().tailored(file)
    }

    fn takes(&mut self, field: Field, said: &Value) -> bool {
        match field {
            Field::Mono => {
                self.mono = said.as_bool();
                self.mono.is_some()
            }

            Field::SilenceUnder => {
                self.silence_under = number_within(said, [QUIETEST_SILENCE, LOUDEST_SILENCE]);
                self.silence_under.is_some()
            }

            Field::LoopsOver => {
                self.loops_over = number_within(said, [SHORTEST_LOOP, LONGEST_LOOP]);
                self.loops_over.is_some()
            }

            Field::MostAcross => {
                self.most_across = said
                    .as_integer()
                    .and_then(|across| u32::try_from(across).ok())
                    .filter(|across| (1..=MOST_ACROSS).contains(across));
                self.most_across.is_some()
            }

            Field::TurnsGreen => {
                self.turns_green = said.as_bool();
                self.turns_green.is_some()
            }

            Field::AsNumbers => {
                self.as_numbers = said.as_bool();
                self.as_numbers.is_some()
            }

            Field::Packs => {
                self.packs = said.as_bool();
                self.packs.is_some()
            }

            Field::Scale => {
                self.scale = number_within(said, [SMALLEST_SCALE, LARGEST_SCALE]);
                self.scale.is_some()
            }

            Field::Turned => {
                self.turned = said.as_array().and_then(|parts| {
                    let [x, y, z] = parts.as_slice() else {
                        return None;
                    };

                    Some([
                        number_within(x, [-FURTHEST_TURN, FURTHEST_TURN])?,
                        number_within(y, [-FURTHEST_TURN, FURTHEST_TURN])?,
                        number_within(z, [-FURTHEST_TURN, FURTHEST_TURN])?,
                    ])
                });
                self.turned.is_some()
            }

            Field::LeavesOut => {
                self.leaves_out = said
                    .as_array()
                    .filter(|parts| parts.len() <= MOST_LEFT_OUT)
                    .and_then(|parts| {
                        parts
                            .iter()
                            .map(|part| Pattern::read(part.as_str()?).ok())
                            .collect()
                    });
                self.leaves_out.is_some()
            }

            Field::ClipsASecond => {
                self.clips_a_second = said
                    .as_integer()
                    .and_then(|rate| u32::try_from(rate).ok())
                    .filter(|rate| (FEWEST_CLIPS_A_SECOND..=MOST_CLIPS_A_SECOND).contains(rate));
                self.clips_a_second.is_some()
            }
        }
    }

    fn written_into(&self, table: &mut Table) {
        let said = [
            (Field::Mono, self.mono.map(Value::Boolean)),
            (Field::SilenceUnder, self.silence_under.map(Value::Float)),
            (Field::LoopsOver, self.loops_over.map(Value::Float)),
            (
                Field::MostAcross,
                self.most_across.map(|across| Value::Integer(across.into())),
            ),
            (Field::TurnsGreen, self.turns_green.map(Value::Boolean)),
            (Field::AsNumbers, self.as_numbers.map(Value::Boolean)),
            (Field::Packs, self.packs.map(Value::Boolean)),
            (Field::Scale, self.scale.map(Value::Float)),
            (
                Field::Turned,
                self.turned
                    .map(|three| Value::Array(three.into_iter().map(Value::Float).collect())),
            ),
            (
                Field::LeavesOut,
                self.leaves_out.as_ref().map(|names| {
                    Value::Array(
                        names
                            .iter()
                            .map(|name| Value::String(name.as_str().to_owned()))
                            .collect(),
                    )
                }),
            ),
            (
                Field::ClipsASecond,
                self.clips_a_second.map(|rate| Value::Integer(rate.into())),
            ),
        ];

        for (field, said) in said {
            if let Some(said) = said {
                table.insert(field.key().to_owned(), said);
            }
        }
    }
}

impl Rule {
    pub fn of_one(name: &str, says: Tailored) -> Option<Self> {
        Some(Self {
            named: Some(Pattern::read(name).ok()?),
            says,
            besides: Table::new(),
        })
    }

    fn read(mut table: Table) -> Self {
        let named = table
            .get(NAMED)
            .and_then(Value::as_str)
            .and_then(|named| Pattern::read(named).ok());
        let mut says = Tailored::default();

        if named.is_some() {
            table.remove(NAMED);
        }

        table.retain(|key, said| Field::of(key).is_none_or(|field| !says.takes(field, said)));

        Self {
            named,
            says,
            besides: table,
        }
    }

    fn written(&self) -> Table {
        let mut table = self.besides.clone();

        if let Some(named) = &self.named {
            table.insert(NAMED.to_owned(), Value::String(named.as_str().to_owned()));
        }

        self.says.written_into(&mut table);

        table
    }

    pub fn names(&self, file: &str) -> bool {
        self.named.as_ref().is_some_and(|named| named.names(file))
    }

    fn amiss(&self, rule: usize) -> Vec<Amiss> {
        let of_its_name = || match self.besides.get(NAMED).and_then(Value::as_str) {
            None => Amiss::Unnamed { rule },

            Some(named) => match Pattern::read(named) {
                Err(Unnamed::TooLong) => Amiss::TooLong { rule },
                _ => Amiss::LeadsOut {
                    rule,
                    named: named.to_owned(),
                },
            },
        };
        let of_its_keys = self
            .besides
            .keys()
            .filter(|key| key.as_str() != NAMED)
            .map(|key| match Field::of(key) {
                Some(field) => Amiss::OutOfRange { rule, field },
                None => Amiss::UnknownOfARule {
                    rule,
                    key: key.clone(),
                },
            });

        let says_nothing = self.says.says_nothing() && self.besides.is_empty();

        self.named
            .is_none()
            .then(of_its_name)
            .into_iter()
            .chain(of_its_keys)
            .chain(says_nothing.then_some(Amiss::SaysNothing { rule }))
            .collect()
    }
}

impl PartialEq for Rules {
    fn eq(&self, other: &Self) -> bool {
        self.written() == other.written()
    }
}

impl Rules {
    pub fn read(text: &str) -> Result<Self> {
        let mut besides = undated(text)?;

        let are_rules = matches!(
            besides.get(FILES),
            Some(Value::Array(rules))
                if rules.len() <= MOST_RULES && rules.iter().all(Value::is_table)
        );

        if !are_rules {
            return Ok(Self {
                rules: Vec::new(),
                besides,
            });
        }

        let rules = match besides.remove(FILES) {
            Some(Value::Array(rules)) => rules
                .into_iter()
                .filter_map(|rule| match rule {
                    Value::Table(table) => Some(Rule::read(table)),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };

        Ok(Self { rules, besides })
    }

    pub fn at(path: &Path) -> Result<Self> {
        let bytes = read_whole(path, MOST_BYTES)?;
        let text = String::from_utf8(bytes).map_err(|_| Error::NotNamedAsRules)?;

        Self::read(&text)
    }

    pub fn written(&self) -> String {
        let mut table = self.besides.clone();
        let rules: Vec<Value> = self
            .rules
            .iter()
            .map(|rule| Value::Table(rule.written()))
            .collect();

        if !rules.is_empty() {
            table.insert(FILES.to_owned(), Value::Array(rules));
        }

        format!(
            "{KIND_KEY} = \"{KIND}\"\n{VERSION_KEY} = {}\n\n{table}",
            STEPS.len() + 1
        )
    }

    pub fn keep(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()])
    }

    pub fn amiss(&self) -> Vec<Amiss> {
        let of_the_file = self.besides.iter().map(|(key, said)| match said {
            Value::Array(rules) if key == FILES && rules.len() > MOST_RULES => {
                Amiss::TooManyRules { most: MOST_RULES }
            }

            _ if key == FILES => Amiss::NotRules,
            _ => Amiss::Unknown { key: key.clone() },
        });
        let of_its_rules = self
            .rules
            .iter()
            .enumerate()
            .flat_map(|(at, rule)| rule.amiss(at + 1));

        of_the_file.chain(of_its_rules).collect()
    }

    pub fn say_of(&self, file: &str) -> Tailored {
        self.rules
            .iter()
            .rev()
            .filter(|rule| rule.names(file))
            .fold(Tailored::default(), |later, rule| {
                later.or(rule.says.clone())
            })
    }

    pub fn says_of_one(&self, file: &str) -> Tailored {
        self.rules
            .iter()
            .rev()
            .filter(|rule| rule.is_of_one(file))
            .fold(Tailored::default(), |later, rule| {
                later.or(rule.says.clone())
            })
    }

    pub fn says_from_now_on_of_one(&mut self, file: &str, says: Tailored) {
        for rule in &mut self.rules {
            if rule.is_of_one(file) {
                rule.says = Tailored::default();
            }
        }

        self.rules
            .retain(|rule| !(rule.is_of_one(file) && rule.besides.is_empty()));

        if !says.says_nothing() {
            self.rules.extend(Rule::of_one(file, says));
        }
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let named: BTreeSet<&str> = [self, before]
            .into_iter()
            .flat_map(|rules| &rules.rules)
            .filter_map(|rule| Some(rule.named.as_ref()?.as_str()))
            .collect();
        let mut taking = theirs.clone();

        for name in named {
            let [mine, was, is] = [self, before, theirs].map(|rules| rules.says_of_one(name));

            let says = mine.taking_what_changed(was, is.clone());

            if says != is {
                taking.says_from_now_on_of_one(name, says);
            }
        }

        taking
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.besides.is_empty()
    }

    pub fn touches(&self, name: &str, is_a_folder: bool) -> bool {
        self.rules
            .iter()
            .any(|rule| rule.named_anew(name, name, is_a_folder).is_some())
    }

    pub fn names_anew(&mut self, from: &str, to: &str, is_a_folder: bool) -> bool {
        let mut changed = false;

        for rule in &mut self.rules {
            if let Some(anew) = rule.named_anew(from, to, is_a_folder)
                && rule.named.as_ref() != Some(&anew)
            {
                rule.named = Some(anew);
                changed = true;
            }
        }

        changed
    }

    pub fn hands_over(&mut self, from: &str, to: &str, is_a_folder: bool, into: &mut Self) -> bool {
        let mut moved = false;
        let mut kept = Vec::with_capacity(self.rules.len());

        for mut rule in self.rules.drain(..) {
            if let Some(anew) = rule.named_anew(from, to, is_a_folder) {
                rule.named = Some(anew);
                into.rules.push(rule);
                moved = true;
            } else {
                kept.push(rule);
            }
        }

        self.rules = kept;
        moved
    }
}

impl Rule {
    fn is_of_one(&self, file: &str) -> bool {
        self.named
            .as_ref()
            .is_some_and(|named| named.as_str() == file)
    }

    fn named_anew(&self, from: &str, to: &str, is_a_folder: bool) -> Option<Pattern> {
        let named = self.named.as_ref().filter(|named| !named.has_a_star())?;
        let text = named.as_str();

        if !is_a_folder {
            return (text == from).then(|| Pattern::read(to).ok()).flatten();
        }

        let rest = text
            .strip_prefix(from)
            .and_then(|rest| rest.strip_prefix('/'))
            .filter(|rest| !rest.is_empty())?;

        Pattern::read(&format!("{to}/{rest}")).ok()
    }
}

impl Display for Amiss {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { key } => write!(formatter, "{key} is nothing such a file says"),
            Self::NotRules => write!(formatter, "{FILES} is no list of rules, each [[{FILES}]]"),

            Self::TooManyRules { most } => {
                write!(formatter, "it holds more than the {most} rules it may")
            }

            Self::Unnamed { rule } => write!(formatter, "rule {rule} does not say what it is for"),

            Self::LeadsOut { rule, named } => {
                write!(formatter, "rule {rule} names {named}, out of its folder")
            }

            Self::TooLong { rule } => write!(formatter, "rule {rule} names more than can be read"),

            Self::UnknownOfARule { rule, key } => {
                write!(formatter, "rule {rule} says {key}, which nothing knows")
            }

            Self::OutOfRange { rule, field } => {
                write!(formatter, "{} of rule {rule} is ", field.key())?;

                match field {
                    Field::Mono | Field::TurnsGreen | Field::AsNumbers | Field::Packs => {
                        formatter.write_str("neither true nor false")
                    }

                    Field::SilenceUnder => write!(
                        formatter,
                        "no number of decibels from {QUIETEST_SILENCE} to {LOUDEST_SILENCE}"
                    ),
                    Field::LoopsOver => write!(
                        formatter,
                        "no number of seconds from {SHORTEST_LOOP} to {LONGEST_LOOP}"
                    ),

                    Field::MostAcross => {
                        write!(formatter, "no number of texels from 1 to {MOST_ACROSS}")
                    }

                    Field::Scale => write!(
                        formatter,
                        "no number from {SMALLEST_SCALE} to {LARGEST_SCALE}"
                    ),

                    Field::Turned => write!(
                        formatter,
                        "not three angles in degrees from -{FURTHEST_TURN} to {FURTHEST_TURN}"
                    ),

                    Field::LeavesOut => write!(
                        formatter,
                        "no list of at most {MOST_LEFT_OUT} node names or patterns"
                    ),

                    Field::ClipsASecond => write!(
                        formatter,
                        "no whole number of moments a second from {FEWEST_CLIPS_A_SECOND} to {MOST_CLIPS_A_SECOND}"
                    ),
                }
            }

            Self::SaysNothing { rule } => write!(formatter, "rule {rule} asks for nothing"),
        }
    }
}

fn plainly(file: &Path) -> Option<PathBuf> {
    let mut plain = PathBuf::new();

    for part in paths::absolute(file).ok()?.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }

            Component::CurDir => {}
            part => plain.push(part),
        }
    }

    Some(plain)
}

fn named_within(folder: &Path, file: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = file
        .strip_prefix(folder)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect();

    Some(parts?.join("/"))
}

fn told_once(path: &Path, error: &Error) {
    let told = (path.to_owned(), files::when_written(path));

    if TOLD.lock().insert(told) {
        tracing::warn!(
            error = error as &dyn std::error::Error,
            file = %path.display(),
            "what is done to files as they are brought in could not be read"
        );
    }
}

impl InAFolder {
    fn of(folder: &Path) -> Self {
        let path = folder.join(BROUGHT);

        let rules = files::is_file(&path)
            .then(|| Rules::at(&path))
            .and_then(|read| read.inspect_err(|error| told_once(&path, error)).ok());

        Self {
            rules: rules.map(|rules| (path, Arc::new(rules))),
            is_where_a_project_begins: files::is_file(&folder.join(PROJECT)),
        }
    }
}

impl Around {
    pub fn rules(&mut self, folder: &Path) -> Vec<(PathBuf, Arc<Rules>)> {
        let Some(folder) = plainly(folder) else {
            return Vec::new();
        };
        let mut around = Vec::new();

        if files::pack_around(&folder.join(BROUGHT)).is_some() {
            return around;
        }

        for above in folder.ancestors() {
            let here = self
                .folders
                .entry(above.to_owned())
                .or_insert_with(|| InAFolder::of(above));

            around.extend(here.rules.clone());

            if here.is_where_a_project_begins {
                break;
            }
        }

        around
    }

    pub fn says_instead(&mut self, path: &Path, says: &Rules) {
        let Some(path) = plainly(path) else {
            return;
        };
        let Some(folder) = path.parent() else {
            return;
        };

        self.folders
            .entry(folder.to_owned())
            .or_insert_with(|| InAFolder::of(folder))
            .rules = Some((path.clone(), Arc::new(says.clone())));
    }

    pub fn said_of(&mut self, file: &Path) -> Vec<SaidBy> {
        let suits_nothing = Field::ALL.into_iter().all(|field| !field.suits(file));
        let Some(file) = plainly(file).filter(|_| !suits_nothing) else {
            return Vec::new();
        };

        self.rules(file.parent().unwrap_or(Path::new("")))
            .into_iter()
            .filter_map(|(by, rules)| {
                let says = rules
                    .say_of(&named_within(by.parent()?, &file)?)
                    .as_suits(&file);

                (!says.says_nothing()).then_some(SaidBy { file: by, says })
            })
            .collect()
    }

    pub fn tailored(&mut self, file: &Path) -> Tailored {
        self.said_of(file)
            .into_iter()
            .fold(Tailored::default(), |nearer, by| nearer.or(by.says))
    }
}

#[cfg(test)]
pub mod tests;
