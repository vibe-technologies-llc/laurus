use std::{collections::BTreeSet, fmt, ops::Range};

use laurus_runtime::{
    Condition, Error as Misread, Gait, Motion, Repertoire, Space, State, Value as Valued, Way,
};
use laurus_scene::{Id, Part, Parts, Written};

use crate::{
    document::{Document, Hand},
    moving::{GAIT, MOTION, REPERTOIRE, SPACE, STATE, VALUE, WAY},
};

pub const MAKES_A_STATE: &str = "make a state";
pub const RENAMES_A_STATE: &str = "rename a state";
pub const CHANGES_A_STATE: &str = "change a state";
pub const MOVES_A_STATE: &str = "move a state";
pub const DELETES_A_STATE: &str = "delete a state";
pub const DRAWS_A_WAY: &str = "draw a way";
pub const CHANGES_A_WAY: &str = "change a way";
pub const DELETES_A_WAY: &str = "delete a way";
pub const BEGINS_HERE: &str = "begin here";
pub const ADDS_A_SAMPLE: &str = "add a sample";
pub const MOVES_A_SAMPLE: &str = "move a sample";
pub const REMOVES_A_SAMPLE: &str = "remove a sample";
pub const WEIGHS_OTHERWISE: &str = "weigh a repertoire otherwise";
pub const MAKES_A_GRAPH: &str = "make a graph";
pub const FIRST_GRAPH: &str = "body";
pub const ACROSS_A_GRID: f32 = 176.0;
pub const DOWN_A_GRID: f32 = 88.0;
const FIRST_STATE: &str = "stands";
const A_NEW_STATE: &str = "state";
const BOXES_ACROSS_A_ROW: usize = 4;
const AND: &str = " and ";
const WITHIN: char = '/';
const DIGITS_OF_A_SAMPLE: f32 = 2.0;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Opened {
    Graph(String),
    Space(String),
    Repertoire(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Boxed<'a> {
    pub id: &'a Id,
    pub state: &'a State,
    pub at: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub of: Option<Id>,
    pub motion: Motion,
    pub states: Vec<(Id, State)>,
    pub ways: Vec<(Id, Way)>,
    pub values: Vec<(Id, Valued)>,
    pub spaces: Vec<(Id, Space)>,
    pub gaits: Vec<(Id, Gait)>,
    pub repertoires: Vec<(Id, Repertoire)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misnamed {
    Nothing,
    Slashed,
    Taken,
}

#[derive(Debug)]
pub struct Fault {
    pub at: Range<usize>,
    pub why: Box<Misread>,
}

impl Opened {
    pub fn name(&self) -> &str {
        match self {
            Self::Graph(name) | Self::Space(name) | Self::Repertoire(name) => name,
        }
    }
}

fn read<T: Part>(written: &Written) -> Option<T> {
    written.part::<T>()
}

pub fn called(words: &[&str]) -> String {
    let mut called = String::new();

    for letter in words.join("-").chars() {
        let letter = letter.to_ascii_lowercase();

        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            called.push(letter);
        } else if !called.is_empty() && !called.ends_with('-') {
            called.push('-');
        }
    }

    let called = called.trim_matches('-');

    if called.is_empty() {
        A_NEW_STATE.to_owned()
    } else {
        called.to_owned()
    }
}

pub fn hung_from<T: Part>(model: &Id, part: &str, value: &T) -> Written {
    Written {
        parent: Some(model.clone()),
        parts: Parts::from([(part.to_owned(), value.written())]),
        ..Written::default()
    }
}

fn put<T: Part>(written: &mut Written, part: &str, value: &T) {
    written.parts.insert(part.to_owned(), value.written());
}

fn tidied(figure: f32, span: f32) -> f32 {
    let step = 10.0_f32.powf((span.max(1e-2)).log10().floor() - DIGITS_OF_A_SAMPLE);

    (figure / step).round() * step
}

impl Chart {
    pub fn of(document: &Document, model: &Id) -> Self {
        let scene = document.scene();
        let mut chart = Self {
            of: Some(model.clone()),
            motion: scene
                .entities
                .get(model)
                .and_then(read::<Motion>)
                .unwrap_or_default(),
            ..Self::default()
        };

        for (id, written) in &scene.entities {
            if written.parent.as_ref() != Some(model) {
                continue;
            }

            let has = |part: &str| written.parts.contains_key(part);

            if has(STATE)
                && let Some(state) = read::<State>(written)
            {
                chart.states.push((id.clone(), state));
            }

            if has(WAY)
                && let Some(way) = read::<Way>(written)
            {
                chart.ways.push((id.clone(), way));
            }

            if has(VALUE)
                && let Some(value) = read::<Valued>(written)
            {
                chart.values.push((id.clone(), value));
            }

            if has(SPACE)
                && let Some(space) = read::<Space>(written)
            {
                chart.spaces.push((id.clone(), space));
            }

            if has(GAIT)
                && let Some(gait) = read::<Gait>(written)
            {
                chart.gaits.push((id.clone(), gait));
            }

            if has(REPERTOIRE)
                && let Some(repertoire) = read::<Repertoire>(written)
            {
                chart.repertoires.push((id.clone(), repertoire));
            }
        }

        chart.states.sort_by(|(one_id, one), (other_id, other)| {
            (&one.of, &one.name, one_id).cmp(&(&other.of, &other.name, other_id))
        });
        chart.values.sort_by(|(one_id, one), (other_id, other)| {
            (&one.name, one_id).cmp(&(&other.name, other_id))
        });

        chart
    }

    pub fn graphs(&self) -> BTreeSet<&str> {
        self.states
            .iter()
            .map(|(_, state)| state.of.as_str())
            .filter(|of| !of.is_empty())
            .collect()
    }

    pub fn spaces(&self) -> BTreeSet<&str> {
        self.spaces
            .iter()
            .map(|(_, space)| space.name.as_str())
            .chain(self.gaits.iter().map(|(_, gait)| gait.of.as_str()))
            .filter(|name| !name.is_empty())
            .collect()
    }

    pub fn repertoires(&self) -> BTreeSet<&str> {
        self.repertoires
            .iter()
            .map(|(_, repertoire)| repertoire.name.as_str())
            .filter(|name| !name.is_empty())
            .collect()
    }

    pub fn is_a_graph(&self, name: &str) -> bool {
        !name.is_empty() && self.states.iter().any(|(_, state)| state.of == name)
    }

    pub fn is_a_space(&self, name: &str) -> bool {
        !name.is_empty()
            && self
                .gaits
                .iter()
                .any(|(_, gait)| !gait.of.is_empty() && gait.of == name)
    }

    pub fn opens(&self, name: &str) -> Option<Opened> {
        if self.is_a_graph(name) {
            Some(Opened::Graph(name.to_owned()))
        } else if self.is_a_space(name) || self.space(name).is_some() {
            Some(Opened::Space(name.to_owned()))
        } else if self.repertoires().contains(name) {
            Some(Opened::Repertoire(name.to_owned()))
        } else {
            None
        }
    }

    pub fn first(&self) -> Option<Opened> {
        self.opens(&self.motion.clip).or_else(|| {
            self.graphs()
                .first()
                .map(|graph| Opened::Graph((*graph).to_owned()))
        })
    }

    pub fn path_to(&self, wanted: &Opened) -> Vec<Opened> {
        let Some(first) = self.first() else {
            return Vec::new();
        };
        let mut paths = vec![vec![first]];
        let mut seen = BTreeSet::new();

        while !paths.is_empty() {
            let mut further = Vec::new();

            for path in paths {
                let Some(last) = path.last() else {
                    continue;
                };

                if last == wanted {
                    return path;
                }

                if !seen.insert(last.clone()) {
                    continue;
                }

                if let Opened::Graph(graph) = last {
                    for (_, state) in self.states_of(graph) {
                        if let Some(opens) = self.opens(&state.plays) {
                            let mut longer = path.clone();

                            longer.push(opens);
                            further.push(longer);
                        }
                    }
                }
            }

            paths = further;
        }

        vec![wanted.clone()]
    }

    pub fn holder_of(&self, id: &Id) -> Option<Opened> {
        if let Some(state) = self.state(id) {
            return Some(Opened::Graph(state.of.clone()));
        }

        if let Some(way) = self.way(id) {
            return Some(Opened::Graph(way.of.clone()));
        }

        if let Some(repertoire) = self.repertoire(id) {
            return Some(Opened::Repertoire(repertoire.name.clone()));
        }

        self.gait(id).map(|gait| Opened::Space(gait.of.clone()))
    }

    pub fn states_of<'a>(&'a self, graph: &str) -> impl Iterator<Item = &'a (Id, State)> {
        self.states
            .iter()
            .filter(move |(_, state)| state.of == graph)
    }

    pub fn ways_of<'a>(&'a self, graph: &str) -> impl Iterator<Item = &'a (Id, Way)> {
        self.ways.iter().filter(move |(_, way)| way.of == graph)
    }

    pub fn gaits_of<'a>(&'a self, space: &str) -> impl Iterator<Item = &'a (Id, Gait)> {
        self.gaits
            .iter()
            .filter(move |(_, gait)| !gait.of.is_empty() && gait.of == space)
    }

    pub fn space(&self, name: &str) -> Option<&Space> {
        self.spaces
            .iter()
            .map(|(_, space)| space)
            .find(|space| space.name == name)
    }

    pub fn state(&self, id: &Id) -> Option<&State> {
        self.states
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, state)| state)
    }

    pub fn way(&self, id: &Id) -> Option<&Way> {
        self.ways
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, way)| way)
    }

    pub fn gait(&self, id: &Id) -> Option<&Gait> {
        self.gaits
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, gait)| gait)
    }

    pub fn repertoire(&self, id: &Id) -> Option<&Repertoire> {
        self.repertoires
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, repertoire)| repertoire)
    }

    pub fn entry(&self, graph: &str) -> Option<&Id> {
        self.states_of(graph)
            .find(|(_, state)| state.begins)
            .or_else(|| self.states_of(graph).next())
            .map(|(id, _)| id)
    }

    pub fn boxes<'a>(&'a self, graph: &'a str) -> Vec<Boxed<'a>> {
        let placed: Vec<Boxed<'a>> = self
            .states_of(graph)
            .filter_map(|(id, state)| {
                Some(Boxed {
                    id,
                    state,
                    at: [state.x?, state.y?],
                })
            })
            .collect();
        let below = placed
            .iter()
            .map(|boxed| boxed.at[1] + DOWN_A_GRID)
            .reduce(f32::max)
            .unwrap_or_default();

        let unplaced = self
            .states_of(graph)
            .filter(|(_, state)| state.x.is_none() || state.y.is_none())
            .enumerate()
            .map(|(at, (id, state))| Boxed {
                id,
                state,
                at: [
                    ACROSS_A_GRID * (at % BOXES_ACROSS_A_ROW) as f32,
                    below + DOWN_A_GRID * (at / BOXES_ACROSS_A_ROW) as f32,
                ],
            });

        placed.into_iter().chain(unplaced).collect()
    }

    pub fn may_name(&self, id: &Id, name: &str) -> Result<(), Misnamed> {
        let graph = self.state(id).map_or("", |state| state.of.as_str());
        let is_taken = self
            .states_of(graph)
            .any(|(other, state)| other != id && state.name == name);

        if name.trim().is_empty() {
            Err(Misnamed::Nothing)
        } else if name.contains(WITHIN) {
            Err(Misnamed::Slashed)
        } else if is_taken {
            Err(Misnamed::Taken)
        } else {
            Ok(())
        }
    }

    fn unused_name(&self, graph: &str) -> String {
        let is_free = |name: &str| !self.states_of(graph).any(|(_, state)| state.name == name);

        (1..)
            .map(|turn| {
                if turn == 1 {
                    A_NEW_STATE.to_owned()
                } else {
                    format!("{A_NEW_STATE}-{turn}")
                }
            })
            .find(|name| is_free(name))
            .unwrap_or_default()
    }

    pub fn span_of(&self, space: &str) -> [[f32; 2]; 2] {
        let mut span = [[f32::INFINITY, f32::NEG_INFINITY]; 2];

        for (_, gait) in self.gaits_of(space) {
            for (axis, figure) in [gait.x, gait.y].into_iter().enumerate() {
                span[axis] = [span[axis][0].min(figure), span[axis][1].max(figure)];
            }
        }

        span.map(|[least, most]| {
            if least > most {
                [0.0, 1.0]
            } else if (most - least).abs() < f32::EPSILON {
                [least - 1.0, most + 1.0]
            } else {
                [least, most]
            }
        })
    }
}

pub fn makes_a_graph(document: &mut Document, model: &Id, clip: &str) -> Option<Id> {
    let id = document.unused(&called(&[model.as_str(), FIRST_STATE]))?;
    let state = State {
        of: FIRST_GRAPH.to_owned(),
        name: FIRST_STATE.to_owned(),
        plays: clip.to_owned(),
        begins: true,
        x: Some(0.0),
        y: Some(0.0),
        ..State::default()
    };

    document.edit(MAKES_A_GRAPH, None, |editing| {
        editing.put(&id, hung_from(model, STATE, &state));

        if let Some(written) = editing.entity(model) {
            let mut motion = read::<Motion>(written).unwrap_or_default();

            motion.clip = FIRST_GRAPH.to_owned();
            motion.state.clear();
            put(written, MOTION, &motion);
        }
    });

    Some(id)
}

pub fn makes_a_state(
    document: &mut Document,
    chart: &Chart,
    graph: &str,
    at: [f32; 2],
) -> Option<Id> {
    let model = chart.of.as_ref()?;
    let name = chart.unused_name(graph);

    let id = document.unused(&called(&[model.as_str(), graph, &name]))?;
    let state = State {
        of: graph.to_owned(),
        name,
        x: Some(at[0].round()),
        y: Some(at[1].round()),
        ..State::default()
    };

    document.edit(MAKES_A_STATE, None, |editing| {
        editing.put(&id, hung_from(model, STATE, &state));
    });

    Some(id)
}

pub fn renames_a_state(
    document: &mut Document,
    chart: &Chart,
    id: &Id,
    name: &str,
    hand: Hand,
) -> Result<(), Misnamed> {
    chart.may_name(id, name)?;

    let Some(state) = chart.state(id) else {
        return Ok(());
    };
    let was = state.name.clone();
    let graph = state.of.clone();

    document.edit(RENAMES_A_STATE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            let mut state = state.clone();

            state.name = name.to_owned();
            put(written, STATE, &state);
        }

        for (way_id, way) in chart.ways_of(&graph) {
            if way.from != was && way.to != was {
                continue;
            }

            if let Some(written) = editing.entity(way_id) {
                let mut way = way.clone();

                if way.from == was {
                    way.from = name.to_owned();
                }

                if way.to == was {
                    way.to = name.to_owned();
                }

                put(written, WAY, &way);
            }
        }
    });

    Ok(())
}

pub fn moves_a_state(document: &mut Document, chart: &Chart, id: &Id, at: [f32; 2], hand: Hand) {
    let Some(state) = chart.state(id) else {
        return;
    };

    document.edit(MOVES_A_STATE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            let mut state = state.clone();

            state.x = Some(at[0].round());
            state.y = Some(at[1].round());
            put(written, STATE, &state);
        }
    });
}

pub fn deletes_a_state(document: &mut Document, chart: &Chart, id: &Id) {
    let Some(state) = chart.state(id) else {
        return;
    };

    document.edit(DELETES_A_STATE, None, |editing| {
        editing.take(id);

        for (way_id, way) in chart.ways_of(&state.of) {
            if way.from == state.name || way.to == state.name {
                editing.take(way_id);
            }
        }
    });
}

pub fn begins_with(document: &mut Document, chart: &Chart, id: &Id) {
    let Some(graph) = chart.state(id).map(|state| state.of.as_str()) else {
        return;
    };

    document.edit(BEGINS_HERE, None, |editing| {
        for (other, state) in chart.states_of(graph) {
            if state.begins == (other == id) {
                continue;
            }

            if let Some(written) = editing.entity(other) {
                let mut state = state.clone();

                state.begins = other == id;
                put(written, STATE, &state);
            }
        }
    });
}

pub fn draws_a_way(
    document: &mut Document,
    chart: &Chart,
    graph: &str,
    from: &str,
    to: &str,
) -> Option<Id> {
    let model = chart.of.as_ref()?;
    let leaves = if from.is_empty() { "any" } else { from };

    let id = document.unused(&called(&[model.as_str(), leaves, "to", to]))?;
    let way = Way {
        of: graph.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        ..Way::default()
    };

    document.edit(DRAWS_A_WAY, None, |editing| {
        editing.put(&id, hung_from(model, WAY, &way));
    });

    Some(id)
}

pub fn changes_a_way(
    document: &mut Document,
    chart: &Chart,
    id: &Id,
    hand: Hand,
    changes: impl FnOnce(&mut Way),
) {
    let Some(way) = chart.way(id) else {
        return;
    };
    let mut changed = way.clone();

    changes(&mut changed);

    document.edit(CHANGES_A_WAY, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            put(written, WAY, &changed);
        }
    });
}

pub fn changes_a_state(
    document: &mut Document,
    chart: &Chart,
    id: &Id,
    hand: Hand,
    changes: impl FnOnce(&mut State),
) {
    let Some(state) = chart.state(id) else {
        return;
    };
    let mut changed = state.clone();

    changes(&mut changed);

    document.edit(CHANGES_A_STATE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            put(written, STATE, &changed);
        }
    });
}

pub fn sets_a_condition(
    document: &mut Document,
    chart: &Chart,
    id: &Id,
    typed: &str,
    hand: Hand,
) -> Result<(), Fault> {
    if let Some(fault) = fault_in(typed) {
        return Err(fault);
    }

    let read = Condition::read(typed)
        .map(|condition| condition.to_string())
        .unwrap_or_default();

    changes_a_way(document, chart, id, hand, |way| way.when = read);

    Ok(())
}

pub fn deletes(document: &mut Document, named: &'static str, id: &Id) {
    document.edit(named, None, |editing| editing.take(id));
}

pub fn adds_a_sample(
    document: &mut Document,
    chart: &Chart,
    space: &str,
    clip: &str,
    at: [f32; 2],
) -> Option<Id> {
    let model = chart.of.as_ref()?;
    let id = document.unused(&called(&[model.as_str(), space, clip]))?;
    let gait = Gait {
        of: space.to_owned(),
        clip: clip.to_owned(),
        x: at[0],
        y: at[1],
    };

    document.edit(ADDS_A_SAMPLE, None, |editing| {
        editing.put(&id, hung_from(model, GAIT, &gait));
    });

    Some(id)
}

pub fn moves_a_sample(document: &mut Document, chart: &Chart, id: &Id, at: [f32; 2], hand: Hand) {
    let Some(gait) = chart.gait(id) else {
        return;
    };
    let [across, down] = chart.span_of(&gait.of).map(|[least, most]| most - least);
    let mut moved = gait.clone();

    moved.x = tidied(at[0], across);
    moved.y = tidied(at[1], down);

    document.edit(MOVES_A_SAMPLE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            put(written, GAIT, &moved);
        }
    });
}

pub fn changes_a_sample(
    document: &mut Document,
    chart: &Chart,
    id: &Id,
    hand: Hand,
    changes: impl FnOnce(&mut Gait),
) {
    let Some(gait) = chart.gait(id) else {
        return;
    };
    let mut changed = gait.clone();

    changes(&mut changed);

    document.edit(MOVES_A_SAMPLE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            put(written, GAIT, &changed);
        }
    });
}

pub fn weighs_otherwise(document: &mut Document, id: &Id, hand: Hand, weighed: &Repertoire) {
    document.edit(WEIGHS_OTHERWISE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            put(written, REPERTOIRE, weighed);
        }
    });
}

pub fn fault_in(typed: &str) -> Option<Fault> {
    let why = Condition::read(typed).err()?;
    let mut begins = 0;
    let ends: Vec<usize> = typed
        .match_indices(AND)
        .map(|(at, _)| at)
        .chain([typed.len()])
        .collect();

    for end in ends {
        let clause = &typed[begins..end];
        let trimmed = clause.trim_start();

        let at = begins + clause.len() - trimmed.len()..begins + clause.trim_end().len();

        if clause.trim().is_empty() {
            let around = begins.saturating_sub(AND.len())..(end + AND.len()).min(typed.len());

            return Some(Fault {
                at: around,
                why: Box::new(why),
            });
        }

        if let Err(why) = Condition::read(clause) {
            return Some(Fault {
                at,
                why: Box::new(why),
            });
        }

        begins = end + AND.len();
    }

    Some(Fault {
        at: 0..typed.len(),
        why: Box::new(why),
    })
}

impl fmt::Display for Misnamed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Nothing => "A state has to have a name",
            Self::Slashed => "A slash is only for the states within another",
            Self::Taken => "Another state of this graph has that name",
        })
    }
}

#[cfg(test)]
pub mod tests;
