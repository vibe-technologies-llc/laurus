pub(crate) mod by_hand;
mod edited;
mod faults;
mod laid;
mod sorts;
mod told;
mod untold;

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use toml::{Table, value::Array};

pub(crate) use self::edited::free_name;
use self::sorts::{
    COAT, COAT_NORMAL, COAT_ROUGHNESS, GRAIN, GRAIN_TURNED, HOLDS_CHANNELS, HOLDS_COLOUR,
    HOLDS_DATA, HOLDS_FINISH, HOLDS_RELIEF, LETS_THROUGH, NOTHING_GOES_THROUGH, OPACITY, Of, SEEPS,
    SEEPS_FORWARD, SEEPS_MILLIMETRES, SHEEN, SHEEN_ROUGHNESS, WHOLLY_THERE,
};
pub use self::{
    by_hand::{Lent, Met, Seen, Untold, seen_by_hand},
    edited::{Copied, NotDone},
    faults::{Fault, What},
    laid::{A_SOCKET, ACROSS_A_COLUMN, DOWN_A_ROW, HEAD},
    sorts::{
        A_BALL, A_BOX, A_POINT, A_RING, ALONG_ITS_WAY, ALREADY_GOING, AS_IT_STRIKES, AT_ITS_BIRTH,
        AT_ITS_END, About, CARRIED, COLUMNS, Carries, DOES, EASED, FARTHEST, FILE, GIVES, HINT,
        HOLDS, Holds, Making, OF, OFFERED, Output, READS, ROWS, SEED, SHAPE, STOPS, Setting,
        Socket, Sort, TAKES, TEXT, USUAL, Unwired, VALUE, WAY, WHEN,
    },
    told::{As, MOST_WORDS_HELD, Told, is_held},
    untold::{Kept as KeptAsCode, Lines, NotUntold, ReadAsNodes, Report, Why, Written},
};
use crate::{
    error::{Error, Result},
    id::Id,
    shared::may_read_a_shared_value,
    value::Value,
};

const IS: &str = "is";
const LIES: &str = "lies";
const NODES: &str = "nodes";
const TAKEN_NAMES: [&str; 5] = [IS, LIES, NODES, HINT, OFFERED];
const OUTPUT: char = '.';
const SAID_AS: &str = ": ";
const LONGEST_ID: usize = 48;
pub const MOST_NODES: usize = 256;
pub const DEEPEST_GROUP: usize = 4;
pub const MOST_STOPS: usize = 8;
pub const MOST_TAKEN: usize = 8;
const LONGEST_TEXT: usize = 16 << 10;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wire {
    pub from: Id,
    pub gives: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Wire(Wire),
    Value(Value),
    Two([f64; 2]),
    Stops(Vec<[f64; 4]>),
    Named(Vec<(String, Carries)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub is: Sort,
    pub lies: Option<[f64; 2]>,
    pub says: BTreeMap<String, Said>,
    pub within: Nodes,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nodes {
    pub each: BTreeMap<Id, Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misread {
    IsNoTable,
    IsNoName,
    IsNoSharedName,
    IsNoSort,
    HasNoSuchField,
    IsOfAnotherKind,
    IsOutOfRange,
    IsTakenAlready,
    IsTooLong,
    AreTooMany,
    AreTooDeep,
}

impl fmt::Display for Misread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::IsNoTable => "it is written as something other than a table",

            Self::IsNoName => {
                "it is no name: small letters, digits and single dashes, a letter first, make one"
            }

            Self::IsNoSharedName => {
                "it names no shared value: letters, digits and dashes do, after its pack and a slash where one has it"
            }

            Self::IsNoSort => "there is no node of that sort",
            Self::HasNoSuchField => "a node of its sort has nothing of that name",
            Self::IsOfAnotherKind => "it is of another kind",
            Self::IsOutOfRange => "it is past what can be used",
            Self::IsTakenAlready => "that name means something else already",
            Self::IsTooLong => "it is too long",
            Self::AreTooMany => "there are too many",
            Self::AreTooDeep => "groups lie too deep within one another",
        })
    }
}

impl fmt::Display for Wire {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.from)?;

        match &self.gives {
            Some(gives) => write!(formatter, "{OUTPUT}{gives}"),
            None => Ok(()),
        }
    }
}

pub fn may_name_a_node(name: &str) -> bool {
    name.len() <= LONGEST_ID
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn may_name_what_is_taken(name: &str) -> bool {
    may_name_a_node(name) && !TAKEN_NAMES.contains(&name) && ![TEXT, TAKES, GIVES].contains(&name)
}

impl Wire {
    pub const fn first_of(from: Id) -> Self {
        Self { from, gives: None }
    }

    fn read(text: &str) -> Option<Self> {
        let (from, gives) = match text.split_once(OUTPUT) {
            Some((from, gives)) => (from, Some(gives)),
            None => (text, None),
        };
        let is_an_output = |name: &str| {
            !name.is_empty()
                && name.len() <= LONGEST_ID
                && name.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte)
                })
        };

        (may_name_a_node(from) && gives.is_none_or(is_an_output)).then_some(Self {
            from: Id::new(from)?,
            gives: gives.map(str::to_owned),
        })
    }
}

fn number_in(written: &toml::Value) -> std::result::Result<f64, Misread> {
    let number = match written {
        toml::Value::Float(number) => *number,
        toml::Value::Integer(number) => *number as f64,
        _ => return Err(Misread::IsOfAnotherKind),
    };

    (number.abs() <= FARTHEST)
        .then_some(number)
        .ok_or(Misread::IsOutOfRange)
}

fn numbers_in(written: &toml::Value) -> std::result::Result<Vec<f64>, Misread> {
    match written {
        toml::Value::Array(array) if array.len() <= 4 => array.iter().map(number_in).collect(),
        toml::Value::Array(_) => Err(Misread::AreTooMany),
        _ => Err(Misread::IsOfAnotherKind),
    }
}

fn read_at_a_socket(
    written: &toml::Value,
    takes: Option<Carries>,
) -> std::result::Result<Said, Misread> {
    let most = match takes {
        None => Some(3),
        Some(Carries::Switch) => Some(1),
        Some(carries) => carries.numbers(),
    };

    let fits = |count: usize| {
        most.is_some_and(|most| count <= most)
            .then_some(())
            .ok_or(Misread::IsOfAnotherKind)
    };

    match written {
        toml::Value::String(text) => Wire::read(text).map(Said::Wire).ok_or(Misread::IsNoName),

        toml::Value::Array(_) => {
            let numbers = numbers_in(written)?;

            fits(numbers.len())?;

            match numbers[..] {
                [one, other] => Ok(Said::Two([one, other])),
                [one, other, third] => Ok(Said::Value(Value::Three([one, other, third]))),
                _ => Err(Misread::IsOfAnotherKind),
            }
        }

        written => {
            let number = number_in(written)?;

            fits(1)?;

            Ok(Said::Value(Value::Number(number)))
        }
    }
}

fn read_stops(
    written: &toml::Value,
    are_colours: bool,
) -> std::result::Result<Vec<[f64; 4]>, Misread> {
    let toml::Value::Array(array) = written else {
        return Err(Misread::IsOfAnotherKind);
    };

    if array.is_empty() || array.len() > MOST_STOPS {
        return Err(Misread::AreTooMany);
    }

    array
        .iter()
        .map(|stop| match (&numbers_in(stop)?[..], are_colours) {
            ([at, high], false) => Ok([*at, *high, 0.0, 0.0]),
            ([at, red, green, blue], true) => Ok([*at, *red, *green, *blue]),
            _ => Err(Misread::IsOfAnotherKind),
        })
        .collect()
}

fn read_what_is_taken(
    written: &toml::Value,
) -> std::result::Result<Vec<(String, Carries)>, Misread> {
    let toml::Value::Array(array) = written else {
        return Err(Misread::IsOfAnotherKind);
    };

    if array.len() > MOST_TAKEN {
        return Err(Misread::AreTooMany);
    }

    let mut taken: Vec<(String, Carries)> = Vec::new();

    for one in array {
        let (name, carries) = one
            .as_str()
            .and_then(|text| text.split_once(SAID_AS))
            .ok_or(Misread::IsOfAnotherKind)?;

        if !may_name_a_node(name) {
            return Err(Misread::IsNoName);
        }

        if !may_name_what_is_taken(name) || taken.iter().any(|(other, _)| other == name) {
            return Err(Misread::IsTakenAlready);
        }

        let carries = Carries::named(carries)
            .filter(|carries| *carries != Carries::Picture)
            .ok_or(Misread::IsOfAnotherKind)?;

        taken.push((name.to_owned(), carries));
    }

    Ok(taken)
}

impl Holds {
    fn read(self, written: &toml::Value) -> std::result::Result<Said, Misread> {
        let within = |number: f64, [least, most]: [f64; 2]| {
            (least..=most)
                .contains(&number)
                .then_some(Said::Value(Value::Number(number)))
                .ok_or(Misread::IsOutOfRange)
        };
        let text = |longest: usize| {
            let text = written.as_str().ok_or(Misread::IsOfAnotherKind)?;

            (text.len() <= longest)
                .then(|| Said::Value(Value::Text(text.to_owned())))
                .ok_or(Misread::IsTooLong)
        };

        match self {
            Self::Number { least, most, .. } => within(number_in(written)?, [least, most]),

            Self::Whole { least, most, .. } => {
                let number = number_in(written)?;

                if number.fract() != 0.0 {
                    return Err(Misread::IsOfAnotherKind);
                }

                within(number, [least, most])
            }

            Self::Colour(_) => match numbers_in(written)?[..] {
                [red, green, blue] => [red, green, blue]
                    .iter()
                    .all(|part| (0.0..=1.0).contains(part))
                    .then_some(Said::Value(Value::Three([red, green, blue])))
                    .ok_or(Misread::IsOutOfRange),

                _ => Err(Misread::IsOfAnotherKind),
            },

            Self::Flag(_) => written
                .as_bool()
                .map(|flag| Said::Value(Value::Flag(flag)))
                .ok_or(Misread::IsOfAnotherKind),

            Self::OneOf(choices) => match written.as_str() {
                Some(choice) if choices.contains(&choice) => {
                    Ok(Said::Value(Value::Text(choice.to_owned())))
                }

                Some(_) => Err(Misread::IsOutOfRange),
                None => Err(Misread::IsOfAnotherKind),
            },

            Self::Words | Self::File | Self::EffectFile | Self::Text(_) => text(LONGEST_TEXT),
            Self::Stops { are_colours } => read_stops(written, are_colours).map(Said::Stops),
            Self::Named => read_what_is_taken(written).map(Said::Named),

            Self::Shared => {
                let name = written.as_str().ok_or(Misread::IsOfAnotherKind)?;

                (name.is_empty() || may_read_a_shared_value(name))
                    .then(|| Said::Value(Value::Text(name.to_owned())))
                    .ok_or(Misread::IsNoSharedName)
            }
        }
    }

    pub fn usual(self) -> Said {
        match self {
            Self::Number { usual, .. } | Self::Whole { usual, .. } => {
                Said::Value(Value::Number(usual))
            }

            Self::Colour(usual) => Said::Value(Value::Three(usual)),
            Self::Flag(usual) => Said::Value(Value::Flag(usual)),

            Self::OneOf(choices) => Said::Value(Value::Text(
                choices.first().copied().unwrap_or_default().to_owned(),
            )),

            Self::Words | Self::File | Self::EffectFile | Self::Shared => {
                Said::Value(Value::Text(String::new()))
            }

            Self::Text(usual) => Said::Value(Value::Text(usual.to_owned())),

            Self::Stops { are_colours: true } => {
                Said::Stops(vec![[0.0, 0.02, 0.02, 0.02], [1.0, 0.8, 0.8, 0.8]])
            }

            Self::Stops { are_colours: false } => {
                Said::Stops(vec![[0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0]])
            }

            Self::Named => Said::Named(vec![("a".to_owned(), Carries::Number)]),
        }
    }
}

impl Said {
    fn written(&self, are_colours: bool) -> toml::Value {
        let array = |numbers: &[f64]| {
            toml::Value::Array(numbers.iter().copied().map(toml::Value::Float).collect())
        };

        match self {
            Self::Wire(wire) => wire.to_string().into(),
            Self::Value(value) => value.said(),
            Self::Two(two) => array(two),

            Self::Stops(stops) => toml::Value::Array(
                stops
                    .iter()
                    .map(|stop| array(&stop[..if are_colours { 4 } else { 2 }]))
                    .collect::<Array>(),
            ),

            Self::Named(taken) => toml::Value::Array(
                taken
                    .iter()
                    .map(|(name, carries)| format!("{name}{SAID_AS}{}", carries.name()).into())
                    .collect::<Array>(),
            ),
        }
    }
}

struct Reading {
    nodes: usize,
}

fn wrong(node: &str, field: &str, why: Misread) -> Error {
    Error::NodeSaysWrong {
        node: node.to_owned(),
        field: field.to_owned(),
        why,
    }
}

impl Node {
    pub fn new(is: Sort) -> Self {
        Self {
            is,
            lies: None,
            says: BTreeMap::new(),
            within: Nodes::default(),
        }
    }

    #[must_use]
    pub fn saying(mut self, name: &str, said: impl Into<Said>) -> Self {
        self.says.insert(name.to_owned(), said.into());
        self
    }

    fn gives_any(&self, socket: &str) -> bool {
        match self.says.get(socket) {
            None => false,
            Some(Said::Value(Value::Number(grey))) => *grey > 0.0,
            Some(Said::Value(Value::Three(colour))) => colour.iter().any(|part| *part > 0.0),
            Some(_) => true,
        }
    }

    fn read(reading: &mut Reading, name: &str, table: Table, depth: usize) -> Result<Self> {
        let refused = |field: &str, why| wrong(name, field, why);
        let mut table = table;

        let sort = table
            .remove(IS)
            .and_then(|is| Sort::named(is.as_str()?))
            .ok_or_else(|| refused(IS, Misread::IsNoSort))?;
        let mut node = Self::new(sort);

        if let Some(lies) = table.remove(LIES) {
            node.lies = match numbers_in(&lies).map_err(|why| refused(LIES, why))?[..] {
                [across, down] => Some([across, down]),
                _ => return Err(refused(LIES, Misread::IsOfAnotherKind)),
            };
        }

        if sort == Sort::Group {
            let within = match table.remove(NODES) {
                None => Table::new(),
                Some(toml::Value::Table(within)) => within,
                Some(_) => return Err(refused(NODES, Misread::IsNoTable)),
            };

            if depth == DEEPEST_GROUP {
                return Err(refused(NODES, Misread::AreTooDeep));
            }

            node.within = Nodes::read_within(reading, within, depth + 1)?;

            if let Some(taken) =
                node.within.each.iter().find(|(id, node)| {
                    node.is == Sort::Takes && !may_name_what_is_taken(id.as_str())
                })
            {
                return Err(wrong(taken.0.as_str(), IS, Misread::IsTakenAlready));
            }
        }

        for setting in sort.about().settings {
            if let Some((field, written)) = table.remove_entry(setting.name) {
                let said = setting
                    .holds
                    .read(&written)
                    .map_err(|why| refused(&field, why))?;

                node.says.insert(field, said);
            }
        }

        let has_sockets_of_its_own = matches!(sort, Sort::Code | Sort::Group);

        for (field, written) in table {
            let said = match node.socket(&field) {
                Some(socket) => read_at_a_socket(&written, Some(socket.takes)),

                None if has_sockets_of_its_own && may_name_what_is_taken(&field) => {
                    read_at_a_socket(&written, None)
                }

                None => Err(Misread::HasNoSuchField),
            };

            node.says
                .insert(field.clone(), said.map_err(|why| refused(&field, why))?);
        }

        Ok(node)
    }

    fn written(&self) -> Table {
        let mut table = Table::from_iter([(IS.to_owned(), self.is.about().name.into())]);

        if let Some([across, down]) = self.lies {
            table.insert(
                LIES.to_owned(),
                toml::Value::Array(vec![across.into(), down.into()]),
            );
        }

        for (name, said) in &self.says {
            let are_colours = self.is.has_stops_of_colours();

            table.insert(name.clone(), said.written(are_colours));
        }

        if self.is == Sort::Group {
            table.insert(NODES.to_owned(), self.within.table().into());
        }

        table
    }

    pub fn setting(&self, name: &str) -> Option<Cow<'_, Said>> {
        self.says.get(name).map(Cow::Borrowed).or_else(|| {
            self.is
                .about()
                .setting(name)
                .map(|setting| Cow::Owned(setting.holds.usual()))
        })
    }

    pub fn number(&self, name: &str) -> f64 {
        match self.setting(name).as_deref() {
            Some(Said::Value(Value::Number(number))) => *number,
            _ => 0.0,
        }
    }

    pub fn flag(&self, name: &str) -> bool {
        matches!(
            self.setting(name).as_deref(),
            Some(Said::Value(Value::Flag(true)))
        )
    }

    pub fn text(&self, name: &str) -> String {
        match self.setting(name).as_deref() {
            Some(Said::Value(Value::Text(text))) => text.clone(),
            _ => String::new(),
        }
    }

    pub fn stops(&self) -> Vec<[f64; 4]> {
        match self.setting(STOPS).as_deref() {
            Some(Said::Stops(stops)) => stops.clone(),
            _ => Vec::new(),
        }
    }

    pub fn taken(&self) -> Vec<(String, Carries)> {
        match self.setting(TAKES).as_deref() {
            Some(Said::Named(taken)) => taken.clone(),
            _ => Vec::new(),
        }
    }

    pub fn wire(&self, socket: &str) -> Option<&Wire> {
        match self.says.get(socket) {
            Some(Said::Wire(wire)) if self.is.about().setting(socket).is_none() => Some(wire),
            _ => None,
        }
    }

    pub fn wires(&self) -> impl Iterator<Item = (&str, &Wire)> {
        self.says.iter().filter_map(|(socket, said)| match said {
            Said::Wire(wire) => Some((socket.as_str(), wire)),
            _ => None,
        })
    }

    fn works_on(&self) -> Carries {
        Carries::named(&self.text(OF)).unwrap_or(Carries::Number)
    }

    fn is_of(&self, of: Of) -> Carries {
        match of {
            Of::This(carries) => carries,
            Of::TheNode => self.works_on(),
        }
    }

    pub fn sockets(&self) -> Vec<Socket> {
        let of_its_sort = self.is.about().takes.iter().map(|taken| {
            let takes = self.is_of(taken.of);
            let is_numbers = takes.numbers().is_some();

            Socket {
                name: taken.name.into(),
                takes,
                also: (self.is == Sort::Picture && takes == Carries::Spot)
                    .then_some(Carries::Sides),
                unwired: match taken.unwired {
                    Unwired::Own { .. } if !is_numbers => takes.unwired(),
                    unwired => unwired,
                },
                says: taken.says.into(),
            }
        });

        let of_its_own: Vec<(String, Carries, String)> = match self.is {
            Sort::Code => self
                .taken()
                .into_iter()
                .map(|(name, carries)| {
                    (
                        name,
                        carries,
                        "What the lines call by this name.".to_owned(),
                    )
                })
                .collect(),

            Sort::Group => self
                .within
                .each
                .iter()
                .filter(|(_, node)| node.is == Sort::Takes)
                .map(|(id, node)| (id.to_string(), node.works_on(), node.text(HINT)))
                .collect(),

            _ => Vec::new(),
        };

        of_its_sort
            .chain(of_its_own.into_iter().map(|(name, takes, says)| Socket {
                name: name.into(),
                takes,
                also: None,
                unwired: takes.unwired(),
                says: says.into(),
            }))
            .collect()
    }

    pub fn socket(&self, name: &str) -> Option<Socket> {
        self.sockets()
            .into_iter()
            .find(|socket| socket.name == name)
    }

    pub fn outputs(&self) -> Vec<Output> {
        let output = |name: &'static str, gives: Carries, says: &'static str| Output {
            name: name.into(),
            gives,
            says: says.into(),
        };

        match self.is {
            Sort::Picture => {
                let mut outputs = match self.text(HOLDS).as_str() {
                    HOLDS_COLOUR => vec![
                        output("colour", Carries::Colour, "Its colour there."),
                        output("alpha", Carries::Number, "Its alpha there."),
                    ],
                    HOLDS_RELIEF => vec![output(
                        "normal",
                        Carries::Three,
                        "Which way the surface faces there, for a surface's normal.",
                    )],
                    HOLDS_FINISH => vec![
                        output("roughness", Carries::Number, "How rough it is there."),
                        output("metal", Carries::Number, "How much of a metal it is there."),
                    ],
                    HOLDS_CHANNELS => vec![
                        output("red", Carries::Number, "Its red there."),
                        output("green", Carries::Number, "Its green there."),
                        output("blue", Carries::Number, "Its blue there."),
                        output("alpha", Carries::Number, "Its alpha there."),
                    ],
                    _ => vec![output(
                        VALUE,
                        Carries::Number,
                        "The value it holds there, which is its red.",
                    )],
                };

                outputs.push(output(
                    "picture",
                    Carries::Picture,
                    "The picture itself, to be read elsewhere on it by another node.",
                ));
                outputs
            }

            Sort::Code => vec![output(
                VALUE,
                Carries::named(&self.text(GIVES)).unwrap_or(Carries::Number),
                "What the lines return.",
            )],

            Sort::Group => self
                .within
                .each
                .iter()
                .filter(|(_, node)| node.is == Sort::Gives)
                .map(|(id, node)| Output {
                    name: id.to_string().into(),
                    gives: node.works_on(),
                    says: node.text(HINT).into(),
                })
                .collect(),

            _ => self
                .is
                .about()
                .gives
                .iter()
                .map(|given| output(given.name, self.is_of(given.of), given.says))
                .collect(),
        }
    }

    pub fn output(&self, gives: Option<&str>) -> Option<Output> {
        let mut outputs = self.outputs().into_iter();

        match gives {
            Some(name) => outputs.find(|output| output.name == name),
            None => outputs.next(),
        }
    }

    fn names_a_file(&self) -> bool {
        self.is
            .about()
            .setting(FILE)
            .is_some_and(Setting::names_a_file)
    }

    pub fn is_offered(&self) -> bool {
        matches!(
            self.is,
            Sort::Number | Sort::Colour | Sort::Switch | Sort::Picture
        ) && self.flag(OFFERED)
    }
}

impl From<Value> for Said {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

impl From<f64> for Said {
    fn from(number: f64) -> Self {
        Self::Value(Value::Number(number))
    }
}

impl From<[f64; 3]> for Said {
    fn from(three: [f64; 3]) -> Self {
        Self::Value(Value::Three(three))
    }
}

impl From<bool> for Said {
    fn from(flag: bool) -> Self {
        Self::Value(Value::Flag(flag))
    }
}

impl From<&str> for Said {
    fn from(text: &str) -> Self {
        Self::Value(Value::Text(text.to_owned()))
    }
}

impl From<Wire> for Said {
    fn from(wire: Wire) -> Self {
        Self::Wire(wire)
    }
}

impl Nodes {
    pub fn read(table: Table) -> Result<Self> {
        Self::read_within(&mut Reading { nodes: 0 }, table, 0)
    }

    fn read_within(reading: &mut Reading, table: Table, depth: usize) -> Result<Self> {
        let mut each = BTreeMap::new();

        for (name, written) in table {
            let id = Id::new(&name)
                .filter(|_| may_name_a_node(&name))
                .ok_or_else(|| wrong(&name, "", Misread::IsNoName))?;
            let toml::Value::Table(written) = written else {
                return Err(wrong(&name, "", Misread::IsNoTable));
            };

            reading.nodes += 1;

            if reading.nodes > MOST_NODES {
                return Err(wrong(&name, "", Misread::AreTooMany));
            }

            each.insert(id, Node::read(reading, &name, written, depth)?);
        }

        Ok(Self { each })
    }

    pub fn table(&self) -> Table {
        self.each
            .iter()
            .map(|(id, node)| (id.to_string(), node.written().into()))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.each.is_empty()
    }

    pub fn count(&self) -> usize {
        self.each.values().map(|node| 1 + node.within.count()).sum()
    }

    pub fn get(&self, id: &Id) -> Option<&Node> {
        self.each.get(id)
    }

    pub fn at(&self, path: &[Id]) -> Option<&Self> {
        path.iter()
            .try_fold(self, |nodes, id| Some(&nodes.get(id)?.within))
    }

    pub fn at_mut(&mut self, path: &[Id]) -> Option<&mut Self> {
        path.iter()
            .try_fold(self, |nodes, id| Some(&mut nodes.each.get_mut(id)?.within))
    }

    pub fn end(&self) -> Option<&Id> {
        self.each
            .iter()
            .find(|(_, node)| node.is == Sort::End)
            .map(|(id, _)| id)
    }

    pub fn files(&self) -> BTreeSet<String> {
        self.each
            .values()
            .flat_map(|node| {
                let own = node.names_a_file().then(|| node.text(FILE));

                node.within.files().into_iter().chain(own)
            })
            .filter(|file| !file.is_empty())
            .collect()
    }

    pub fn calls_files(&mut self, called: &impl Fn(&str) -> Option<String>) {
        for node in self.each.values_mut() {
            node.within.calls_files(called);

            if node.names_a_file()
                && let Some(Said::Value(Value::Text(file))) = node.says.get_mut(FILE)
                && let Some(anew) = called(file)
            {
                *file = anew;
            }
        }
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let mut taken = self.clone();
        let ids: BTreeSet<&Id> = before.each.keys().chain(theirs.each.keys()).collect();

        for id in ids {
            let [was, is] = [before, theirs].map(|nodes| nodes.get(id));

            if was == is {
                continue;
            }

            let together = match (taken.each.get(id), was, is) {
                (Some(mine), Some(was), Some(is))
                    if [mine, was].iter().all(|node| node.is == is.is) =>
                {
                    Some(mine.taking_what_changed(was, is))
                }

                (_, _, is) => is.cloned(),
            };

            match together {
                Some(node) => taken.each.insert(id.clone(), node),
                None => taken.each.remove(id),
            };
        }

        taken
    }
}

impl Node {
    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let mut taken = self.clone();

        if theirs.lies != before.lies {
            taken.lies = theirs.lies;
        }

        taken.within = self
            .within
            .taking_what_changed(&before.within, &theirs.within);

        for name in before.says.keys().chain(theirs.says.keys()) {
            let said = theirs.says.get(name);

            if said != before.says.get(name) {
                match said {
                    Some(said) => taken.says.insert(name.clone(), said.clone()),
                    None => taken.says.remove(name),
                };
            }
        }

        taken
    }
}

#[cfg(test)]
pub mod tests;
