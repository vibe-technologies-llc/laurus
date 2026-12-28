#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReadId(pub u64);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub title: String,
    pub language: String,
    pub runs_left: bool,
    pub size: [f32; 2],
    pub parts: Vec<Read>,
    pub tops: Vec<ReadId>,
    pub stands_on: Option<ReadId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub id: ReadId,
    pub is: Is,
    pub name: String,
    pub says: String,
    pub described: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub holds: Vec<ReadId>,
    pub speaks_up: bool,
    pub is_off: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Is {
    Group,
    Dialog,
    List,
    Words,
    Picture,
    Filled { share: f64 },
    Button,
    Tick { is_ticked: bool },
    Tab { is_open: bool },
    Option { is_chosen: bool, is_in_a_list: bool },
    Opens { is_open: bool },
    Place { takes: Option<bool> },
    Slider(Slid),
    Field(Typed),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slid {
    pub at: f64,
    pub least: f64,
    pub most: f64,
    pub step: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    pub hint: String,
    pub chosen: [usize; 2],
    pub is_of_lines: bool,
    pub is_secret: bool,
    pub rows_begin: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Asks {
    StandsOnIt,
    ChoosesIt,
    SetsItTo(f64),
    TakesAStep { is_more: bool },
    Writes(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asking {
    pub of: ReadId,
    pub what: Asks,
}

impl Reading {
    pub fn part(&self, id: ReadId) -> Option<&Read> {
        self.parts.iter().find(|part| part.id == id)
    }
}
