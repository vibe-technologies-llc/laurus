mod effecting;
mod of_particles;
mod showing;

use std::{collections::BTreeSet, path::PathBuf};

use laurus_asset::shown_in_srgb;
use laurus_core::SharedKind;
use laurus_runtime::SharedValues;
use laurus_scene::{
    EffectFile, Id, Material, MaterialFile, Part as _, Value,
    nodes::{
        As, Carries, Copied, FILE, GIVES, HOLDS, MOST_NODES, Making, Node, Nodes, NotDone, OF,
        READS, ReadAsNodes, STOPS, Said, Sort, TAKES, USUAL, VALUE, Wire,
    },
};
use tracing::Level;

pub use self::{
    effecting::{Effecting, KnownEffect, flows_or_faults},
    showing::{NotShown, Read, Shown, goes_by_its_nodes, read_as_nodes},
};
use crate::{
    bench::{Ask, Bench, CODE},
    bringing::{Goes, NotTaken, refused},
    document::Hand,
    error::Error,
    files::{Found, Kind},
    filing,
    panels::canvas::{adding::Search, wired::End},
    picked::Picked,
};

const ADDS_A_NODE: &str = "add a node";
const ADDS_PICTURES: &str = "add pictures among the nodes";
const MOVES_NODES: &str = "move nodes";
const JOINS_NODES: &str = "join nodes";
const CUTS_A_WIRE: &str = "cut a wire";
const DELETES_NODES: &str = "delete nodes";
const DUPLICATES_NODES: &str = "duplicate nodes";
const PASTES_NODES: &str = "paste nodes";
const GROUPS_NODES: &str = "group nodes";
const UNGROUPS_NODES: &str = "take a group apart";
const RENAMES_A_NODE: &str = "rename a node";
const CHANGES_A_NODE: &str = "change a node";
const MAKES_IT_OF_NODES: &str = "make a material of nodes";
const TAKES_IT_OVER: &str = "go on with a material in Slang";
const GOES_BACK: &str = "go back to the nodes of a material";
const SHOWS_AS_NODES: &str = "show a material as nodes";
const AN_EFFECT: &str = "effect";
const SHIFTED_BY: f64 = 32.0;
const APART_DOWN: f64 = 168.0;
const PASTED_AS: &str = "pasted";
const MOST_BYTES_OF_A_PICTURE: usize = 64 << 20;
const RELIEF_IS_BLUER_THAN: f32 = 0.8;
const RELIEF_LEANS_LESS_THAN: f32 = 0.2;
const GREY_IS_WITHIN: f32 = 0.02;
const COLOUR: &str = "colour";
const RELIEF: &str = "relief";
const FINISH: &str = "finish";
const DATA: &str = "data";
const SAID_OF_A_PICTURE: [(&str, &[&str]); 4] = [
    (
        FINISH,
        &["orm", "arm", "rma", "finish", "metallicroughness"],
    ),
    (
        RELIEF,
        &[
            "normal", "normals", "nor", "nrm", "norm", "nor-gl", "normalgl", "relief", "bump",
        ],
    ),
    (
        DATA,
        &[
            "rough",
            "roughness",
            "metal",
            "metallic",
            "metalness",
            "ao",
            "occlusion",
            "ambientocclusion",
            "height",
            "disp",
            "displacement",
            "mask",
            "spec",
            "specular",
            "opacity",
            "gloss",
        ],
    ),
    (
        COLOUR,
        &[
            "colour",
            "color",
            "albedo",
            "diff",
            "diffuse",
            "basecolor",
            "basecolour",
            "col",
        ],
    ),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adding {
    pub at: Option<[f32; 2]>,
    pub end: Option<End>,
    pub search: Search,
    pub offers: Option<Vec<Sort>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OfNodes {
    Material(Box<MaterialFile>),
    Effect(EffectFile),
}

#[derive(Default)]
pub struct Noding {
    pub open: Option<String>,
    pub making: Making,
    pub effecting: Effecting,
    pub within: Vec<Id>,
    pub picked: Picked,
    pub is_worked_in: bool,
    pub middle: [f32; 2],
    pub pastes_at: Option<[f32; 2]>,
    pub fits: bool,
    pub adding: Option<Adding>,
    pub stop: Option<(Id, usize)>,
    pub stops_are_worked_on: bool,
    pub reads_it: bool,
    pub asks_whether_to_take_over: bool,
}

fn as_it_lies(at: [f32; 2]) -> [f64; 2] {
    at.map(|part| f64::from(part.round()))
}

fn settles(nodes: &mut Nodes) {
    let laid = nodes.laid();

    for (id, node) in &mut nodes.each {
        node.lies = laid.get(id).copied();
    }
}

fn words_of(file: &str) -> Vec<String> {
    let named = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = named.rsplit_once('.').map_or(named, |(stem, _)| stem);
    let mut words = Vec::new();
    let mut word = String::new();
    let mut is_after_a_small_one = false;

    for letter in stem.chars() {
        let begins_another = letter.is_uppercase() && is_after_a_small_one;

        if (!letter.is_alphanumeric() || begins_another) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }

        if letter.is_alphanumeric() {
            word.extend(letter.to_lowercase());
        }

        is_after_a_small_one = letter.is_lowercase();
    }

    words.push(word);

    let joined: Vec<String> = words.windows(2).map(<[String]>::concat).collect();

    joined.into_iter().chain(words).collect()
}

fn holds_by_its_name(file: &str) -> Option<&'static str> {
    let words = words_of(file);

    SAID_OF_A_PICTURE
        .iter()
        .find(|(_, said)| words.iter().any(|word| said.contains(&word.as_str())))
        .map(|(holds, _)| *holds)
}

fn holds_by_its_texels(texels: &[[u8; 4]]) -> &'static str {
    let count = texels.len().max(1) as f32;
    let mean = |lane: usize| {
        texels
            .iter()
            .map(|texel| f32::from(texel[lane]) / 255.0)
            .sum::<f32>()
            / count
    };
    let [red, green, blue] = [mean(0), mean(1), mean(2)];
    let leans = |mean: f32| (mean - 0.5).abs() < RELIEF_LEANS_LESS_THAN;

    let is_grey = texels.iter().all(|[red, green, blue, _]| {
        let apart = red.max(green).max(blue) - red.min(green).min(blue);

        f32::from(apart) / 255.0 <= GREY_IS_WITHIN
    });

    if is_grey {
        DATA
    } else if blue > RELIEF_IS_BLUER_THAN && leans(red) && leans(green) {
        RELIEF
    } else {
        COLOUR
    }
}

fn node_of_a_file(making: Making, found: &Found, holds: &str) -> Option<Node> {
    match (making, found.kind) {
        (Making::Material, Kind::Picture) => Some(picture_node(&found.file, holds)),
        (Making::Effect, Kind::Picture) => Some(Node::new(Sort::Looks).saying(FILE, &*found.file)),
        (Making::Effect, Kind::Effect) => Some(Node::new(Sort::Effect).saying(FILE, &*found.file)),
        _ => None,
    }
}

pub const fn become_nodes_of(making: Making) -> &'static [Kind] {
    match making {
        Making::Material => &[Kind::Picture],
        Making::Effect => &[Kind::Picture, Kind::Effect],
    }
}

pub fn picture_node(file: &str, holds: &str) -> Node {
    Node::new(Sort::Picture)
        .saying(FILE, file)
        .saying(HOLDS, holds)
}

fn a_group_of_its_own() -> Node {
    let mut group = Node::new(Sort::Group);
    let mut within = Nodes::default();

    let taken = Node {
        lies: Some([0.0, 0.0]),
        ..Node::new(Sort::Takes)
    };

    if let Ok(taken) = within.adds(taken, "a") {
        let given = Node {
            lies: Some([laurus_scene::nodes::ACROSS_A_COLUMN, 0.0]),
            ..Node::new(Sort::Gives)
        };

        within
            .adds(given.saying(VALUE, Wire::first_of(taken)), "out")
            .ok();
    }

    group.within = within;
    group
}

fn reads(name: &str, is: SharedKind) -> Node {
    Node::new(Sort::Shared)
        .saying(READS, name)
        .saying(OF, is.name())
}

fn could_begin_as(sort: Sort) -> Vec<Node> {
    if sort == Sort::Shared {
        SharedKind::ALL.map(|is| reads("", is)).into()
    } else {
        vec![begun(sort)]
    }
}

fn begun(sort: Sort) -> Node {
    if sort == Sort::Group {
        a_group_of_its_own()
    } else {
        Node::new(sort)
    }
}

pub fn joins_at_its_end(nodes: &mut Nodes, id: &Id, end: &End) -> Result<(), NotDone> {
    if end.is_given {
        let wire = nodes.wire_from(&end.node, &end.port);
        let socket = nodes.socket_for(&wire, id).ok_or(NotDone::CannotBeJoined)?;

        return nodes.joins(&wire, (id, &socket));
    }

    let outputs: Vec<String> = nodes
        .get(id)
        .map(|node| {
            node.outputs()
                .into_iter()
                .map(|output| output.name.into_owned())
                .collect()
        })
        .unwrap_or_default();

    outputs
        .into_iter()
        .find_map(|output| {
            let wire = nodes.wire_from(id, &output);

            nodes.joins(&wire, (&end.node, &end.port)).ok()
        })
        .ok_or(NotDone::CannotBeJoined)
}

fn is_joined_there(node: &Node, nodes: &Nodes, end: &End) -> bool {
    let mut tried = nodes.clone();

    tried
        .adds(node.clone(), node.is.about().name)
        .and_then(|id| joins_at_its_end(&mut tried, &id, end))
        .is_ok()
}

fn first_that_fits(shared: &SharedValues, nodes: &Nodes, end: Option<&End>) -> Node {
    let offered: Vec<Node> = shared
        .each()
        .map(|(name, value)| reads(name, value.is.kind()))
        .chain(could_begin_as(Sort::Shared))
        .collect();
    let fits = |node: &&Node| end.is_none_or(|end| is_joined_there(node, nodes, end));

    offered
        .iter()
        .find(fits)
        .or_else(|| offered.first())
        .cloned()
        .unwrap_or_else(|| begun(Sort::Shared))
}

pub fn could_be_added(
    making: Making,
    nodes: &Nodes,
    is_within_a_group: bool,
    end: Option<&End>,
) -> Vec<Sort> {
    Sort::all_of(making)
        .map(|about| about.sort)
        .filter(|sort| match sort {
            Sort::End => !is_within_a_group && nodes.end().is_none(),
            sort => is_within_a_group || !sort.is_only_within_a_group(),
        })
        .filter(|sort| {
            end.is_none_or(|end| {
                could_begin_as(*sort)
                    .into_iter()
                    .any(|node| is_joined_there(&node, nodes, end))
            })
        })
        .collect()
}

impl Noding {
    pub fn opens(&mut self, making: Making, file: &str) {
        if self.open.as_deref() == Some(file) && self.making == making {
            return;
        }

        *self = Self {
            open: Some(file.to_owned()),
            making,
            fits: true,
            ..Self::default()
        };
    }

    pub fn stop_chosen_of(&self, id: &Id) -> Option<usize> {
        self.stop
            .as_ref()
            .filter(|(of, _)| of == id)
            .map(|(_, place)| *place)
    }

    pub fn stands_in(&self, file: &str, within: &[Id]) -> bool {
        self.open.as_deref() == Some(file) && self.within == within
    }

    pub fn chooses(&mut self, id: &Id, adds: bool) {
        if self.picked.chooses(id, adds) {
            self.stop = self.stop.take().filter(|(of, _)| of == id);
        }
    }

    pub fn chooses_all(&mut self, ids: BTreeSet<Id>, adds: bool) {
        self.picked.chooses_all(ids, adds);
    }

    pub fn chooses_nothing(&mut self) {
        self.stop = None;
        self.picked.chooses_nothing();
    }

    pub fn goes_into(&mut self, group: &Id) {
        self.within.push(group.clone());
        self.chooses_nothing();
        self.fits = true;
    }

    pub fn goes_out_to(&mut self, depth: usize) {
        let left = self.within.get(depth).cloned();

        self.within.truncate(depth);
        self.chooses_nothing();
        self.fits = true;

        if let Some(left) = left {
            self.chooses(&left, false);
        }
    }

    pub fn goes_out_of_its_group(&mut self) {
        if let Some(depth) = self.within.len().checked_sub(1) {
            self.goes_out_to(depth);
        }
    }

    pub fn asks_to_add(&mut self, at: Option<[f32; 2]>, end: Option<End>) {
        self.adding = Some(Adding {
            at,
            end,
            ..Adding::default()
        });
    }

    fn lets_go_of_what_is_gone(&mut self, nodes: &Nodes) {
        while !self.within.is_empty()
            && nodes
                .at(&self.within[..self.within.len() - 1])
                .and_then(|around| around.get(self.within.last()?))
                .is_none_or(|node| node.is != Sort::Group)
        {
            self.within.pop();
            self.chooses_nothing();
        }

        let Some(here) = nodes.at(&self.within) else {
            return;
        };

        self.picked.keeps(|id| here.each.contains_key(id));
    }
}

impl Bench {
    pub fn what_is_made_of_nodes(&mut self) -> Option<(String, OfNodes)> {
        if self.noding.open.is_none()
            && let Some(file) = self.material.clone()
        {
            self.noding.opens(Making::Material, &file);
        }

        let file = self.noding.open.clone()?;
        let document = self.document.as_ref()?;

        let held = match self.noding.making {
            Making::Material => OfNodes::Material(Box::new(document.material(&file)?.clone())),
            Making::Effect => OfNodes::Effect(document.effect(&file)?.clone()),
        };
        let nodes = match &held {
            OfNodes::Material(material) => material.nodes(),
            OfNodes::Effect(effect) => Some(effect.nodes()),
        };

        if let Some(nodes) = nodes {
            self.noding.lets_go_of_what_is_gone(nodes);
        }

        Some((file, held))
    }

    fn nodes_here(&self) -> Option<&Nodes> {
        let file = self.noding.open.as_ref()?;

        self.document
            .as_ref()?
            .nodes_of(self.noding.making, file)?
            .at(&self.noding.within)
    }

    pub fn opens_the_nodes(&mut self, file: &str) {
        let is_an_effect = self
            .stands_of(file)
            .is_some_and(|stands| Kind::of(&stands.path) == Some(Kind::Effect));

        if is_an_effect {
            if self.takes_in_an_effect(file) {
                self.noding.opens(Making::Effect, file);
            }

            return;
        }

        self.opens_a_material(file);

        if let Some(file) = self.material.clone() {
            self.noding.opens(Making::Material, &file);
        }
    }

    pub fn makes_an_effect(&mut self, into: Option<&str>) {
        let says = EffectFile::of(Nodes::plain_effect());
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.effect_in(into, AN_EFFECT)?, shelves)));

        if let Some(file) = self.makes_a_file_of_its_own(place, &says) {
            self.asks.push(Ask::OpenNodes(file));
        }
    }

    fn has_the_material_become(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        file: &str,
        becomes: impl FnOnce(&mut MaterialFile),
    ) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        let Some(mut material) = document.material(file).cloned() else {
            return false;
        };

        becomes(&mut material);

        let said = document.has_a_material_say(named, hand, file, &material);

        self.tried(said).is_some()
    }

    fn has_the_nodes<Done>(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        does: impl FnOnce(&mut Nodes, &[Id]) -> Result<Done, NotDone>,
    ) -> Option<Done> {
        let file = self.noding.open.clone()?;
        let within = self.noding.within.clone();
        let making = self.noding.making;
        let document = self.document.as_mut()?;

        let mut nodes = document.nodes_of(making, &file)?.clone();

        let done = does(&mut nodes, &within).and_then(|done| {
            (nodes.count() <= MOST_NODES)
                .then_some(done)
                .ok_or(NotDone::TooMany)
        });

        match done {
            Ok(done) => {
                let made = document.is_made_of_nodes((named, hand), making, &file, nodes);

                self.tried(made).map(|()| done)
            }

            Err(why) => {
                self.messages.say(Level::WARN, why.to_string());

                None
            }
        }
    }

    fn works_on_the_nodes<Done>(
        &mut self,
        by: (&'static str, Option<Hand>),
        does: impl FnOnce(&mut Nodes) -> Result<Done, NotDone>,
    ) -> Option<Done> {
        self.has_the_nodes(by, |nodes, within| {
            let here = nodes.at_mut(within).ok_or(NotDone::IsNotThere)?;

            settles(here);
            does(here)
        })
    }

    pub fn adds_a_node(&mut self, sort: Sort, at: [f32; 2], end: Option<&End>) {
        let shared = self.shared.clone();

        let added = self.works_on_the_nodes((ADDS_A_NODE, None), |nodes| {
            let begins = if sort == Sort::Shared {
                first_that_fits(&shared, nodes, end)
            } else {
                begun(sort)
            };
            let node = Node {
                lies: Some(as_it_lies(at)),
                ..begins
            };
            let id = nodes.adds(node, sort.about().name)?;

            if let Some(end) = end {
                joins_at_its_end(nodes, &id, end)?;
            }

            Ok(id)
        });

        if let Some(id) = added {
            self.noding.chooses(&id, false);
        }
    }

    pub fn moves_a_node(&mut self, id: &Id, to: [f32; 2], hand: Hand) {
        let together = if self.noding.picked.chosen.contains(id) {
            self.noding.picked.chosen.clone()
        } else {
            BTreeSet::from([id.clone()])
        };

        self.works_on_the_nodes((MOVES_NODES, Some(hand)), |nodes| {
            let to = to.map(f64::from);
            let from = nodes
                .get(id)
                .and_then(|node| node.lies)
                .ok_or(NotDone::IsNotThere)?;

            let moved = nodes
                .each
                .iter_mut()
                .filter(|(id, _)| together.contains(*id));

            for (_, node) in moved {
                node.lies = node
                    .lies
                    .map(|[x, y]| [x + to[0] - from[0], y + to[1] - from[1]]);
            }

            Ok(())
        });
    }

    pub fn joins_nodes(&mut self, from: (Id, String), to: (&Id, Option<&str>)) {
        self.works_on_the_nodes((JOINS_NODES, None), |nodes| {
            let wire = nodes.wire_from(&from.0, &from.1);
            let (to, socket) = to;

            let socket = match socket {
                Some(socket) => socket.to_owned(),
                None => nodes.socket_for(&wire, to).ok_or(NotDone::CannotBeJoined)?,
            };

            nodes.joins(&wire, (to, &socket))
        });
    }

    pub fn cuts_a_wire(&mut self, to: &Id, socket: &str) {
        self.works_on_the_nodes((CUTS_A_WIRE, None), |nodes| {
            nodes.cuts(to, socket);
            Ok(())
        });
    }

    pub fn deletes_the_chosen_nodes(&mut self) {
        let chosen = self.noding.picked.chosen.clone();

        if chosen.is_empty() {
            return;
        }

        self.works_on_the_nodes((DELETES_NODES, None), |nodes| {
            if chosen
                .iter()
                .all(|id| nodes.get(id).is_some_and(|node| node.is == Sort::End))
            {
                return Err(NotDone::IsWhatIsWorn);
            }

            nodes.removes(&chosen);
            Ok(())
        });
    }

    pub fn chooses_every_node(&mut self) {
        let all = self
            .nodes_here()
            .map(|here| here.each.keys().cloned().collect())
            .unwrap_or_default();

        self.noding.chooses_all(all, false);
    }

    pub fn copies_the_chosen_nodes(&self) -> Option<String> {
        let copied = self.nodes_here()?.copies(&self.noding.picked.chosen);

        (!copied.0.is_empty()).then(|| copied.written())
    }

    fn takes_in_nodes(&mut self, named: &'static str, copied: &Copied, at: Option<[f32; 2]>) {
        let is_within_a_group = !self.noding.within.is_empty();

        let taken = self.works_on_the_nodes((named, None), |nodes| {
            let corner = copied
                .0
                .laid()
                .into_values()
                .reduce(|one, other| [one[0].min(other[0]), one[1].min(other[1])])
                .unwrap_or_default();
            let mut by = at.map_or([SHIFTED_BY; 2], |at| {
                let at = as_it_lies(at);

                [at[0] - corner[0], at[1] - corner[1]]
            });
            let is_taken = |by: [f64; 2]| {
                let at = [corner[0] + by[0], corner[1] + by[1]];

                nodes.each.values().any(|node| node.lies == Some(at))
            };

            while is_taken(by) {
                by = by.map(|by| by + SHIFTED_BY);
            }

            let mut copied = copied.clone();

            settles(&mut copied.0);
            nodes.takes_in(&copied, by, is_within_a_group)
        });

        if let Some(taken) = taken {
            self.noding.chooses_all(taken, false);
        }
    }

    pub fn duplicates_the_chosen_nodes(&mut self) {
        let copied = self
            .copies_the_chosen_nodes()
            .and_then(|text| Copied::read(&text).ok());

        if let Some(copied) = copied {
            self.takes_in_nodes(DUPLICATES_NODES, &copied, None);
        }
    }

    fn where_it_is_pasted(&mut self) -> [f32; 2] {
        self.noding.pastes_at.take().unwrap_or(self.noding.middle)
    }

    pub fn pastes_among_the_nodes(&mut self, text: &str) {
        if let Ok(copied) = Copied::read(text) {
            let at = self.noding.pastes_at.take();

            self.takes_in_nodes(PASTES_NODES, &copied, at);

            return;
        }

        let pictures = pictures_named_in(text);

        if pictures.is_empty() {
            self.messages
                .say(Level::WARN, NotDone::CannotBeCopied.to_string());
        } else {
            let at = self.where_it_is_pasted();

            self.brings_among_the_nodes(pictures, at);
        }
    }

    pub fn groups_the_chosen_nodes(&mut self) {
        let chosen = self.noding.picked.chosen.clone();

        let group = self.works_on_the_nodes((GROUPS_NODES, None), |nodes| nodes.groups(&chosen));

        if let Some(group) = group {
            self.noding.chooses(&group, false);
        }
    }

    pub fn takes_the_chosen_groups_apart(&mut self) {
        let chosen = self.noding.picked.chosen.clone();

        let left = self.works_on_the_nodes((UNGROUPS_NODES, None), |nodes| {
            let groups: Vec<Id> = chosen
                .iter()
                .filter(|id| nodes.get(id).is_some_and(|node| node.is == Sort::Group))
                .cloned()
                .collect();

            if groups.is_empty() {
                return Err(NotDone::IsNoGroup);
            }

            groups.iter().try_fold(BTreeSet::new(), |mut left, group| {
                left.extend(nodes.ungroups(group)?);

                Ok(left)
            })
        });

        if let Some(left) = left {
            self.noding.chooses_all(left, false);
        }
    }

    pub fn calls_a_node(&mut self, id: &Id, anew: &str) {
        let called = self.has_the_nodes((RENAMES_A_NODE, None), |nodes, within| {
            let here = nodes.at_mut(within).ok_or(NotDone::IsNotThere)?;
            let is = here.get(id).ok_or(NotDone::IsNotThere)?.is;
            let anew = here.calls(id, anew)?;

            if let Some((group, around)) = within.split_last()
                && let Some(around) = nodes.at_mut(around)
            {
                around.outside_follows(group, [id, &anew], is);
            }

            Ok(anew)
        });

        if let Some(anew) = called {
            self.noding.picked.is_called(id, &anew);
        }
    }

    pub fn has_a_node_say(&mut self, id: &Id, name: &str, said: Option<Said>, hand: Option<Hand>) {
        self.has_a_node_say_all(id, vec![(name.to_owned(), said)], hand);
    }

    pub fn removes_the_chosen_stop(&mut self) {
        let Some((id, place)) = self.noding.stop.clone() else {
            return;
        };

        let stops = self
            .nodes_here()
            .and_then(|here| here.get(&id))
            .map(Node::stops)
            .filter(|stops| stops.len() > 1 && place < stops.len());

        if let Some(mut stops) = stops {
            stops.remove(place);
            self.noding.stop = Some((id.clone(), place.min(stops.len() - 1)));
            self.has_a_node_say(&id, STOPS, Some(Said::Stops(stops)), None);
        }
    }

    pub fn has_a_node_read(&mut self, id: &Id, name: &str) {
        let is = self.shared.get(name).map(|shared| shared.is.kind());
        let says = [
            Some((READS.to_owned(), Some(name.into()))),
            is.map(|is| (OF.to_owned(), Some(is.name().into()))),
        ];

        self.has_a_node_say_all(id, says.into_iter().flatten().collect(), None);
    }

    fn has_a_node_say_all(
        &mut self,
        id: &Id,
        says: Vec<(String, Option<Said>)>,
        hand: Option<Hand>,
    ) {
        let changes_what_joins = says
            .iter()
            .any(|(name, _)| [OF, HOLDS, TAKES, GIVES].contains(&name.as_str()));

        self.has_the_nodes((CHANGES_A_NODE, hand), |nodes, within| {
            let node = nodes
                .at_mut(within)
                .and_then(|here| here.each.get_mut(id))
                .ok_or(NotDone::IsNotThere)?;

            for (name, said) in says {
                match said {
                    Some(said) => node.says.insert(name, said),
                    None => node.says.remove(&name),
                };
            }

            if changes_what_joins {
                for depth in (0..=within.len()).rev() {
                    if let Some(around) = nodes.at_mut(&within[..depth]) {
                        around.cuts_what_is_wrong();
                    }
                }
            }

            Ok(())
        });
    }

    pub fn has_its_node_given(
        &mut self,
        file: &str,
        name: &str,
        value: Option<&Value>,
        hand: Option<Hand>,
    ) -> bool {
        let offered = self
            .document
            .as_ref()
            .and_then(|document| document.material(file))
            .filter(|material| material.is_of_its_nodes())
            .and_then(MaterialFile::nodes)
            .and_then(|nodes| nodes.offered_as(name));
        let Some(path) = offered else {
            return false;
        };

        self.has_the_material_become((CHANGES_A_NODE, hand), file, |material| {
            let Some(mut nodes) = material.nodes().cloned() else {
                return;
            };
            let node = path
                .split_last()
                .and_then(|(id, within)| nodes.at_mut(within)?.each.get_mut(id));

            if let Some(node) = node {
                let field = if node.is == Sort::Picture {
                    FILE
                } else {
                    USUAL
                };

                match value {
                    Some(value) => node.says.insert(field.to_owned(), value.clone().into()),
                    None => node.says.remove(field),
                };
            }

            material.leaves_a_value_unsaid(name);
            material.is_made_of(Some(nodes));
        })
    }

    pub fn makes_it_of_nodes(&mut self, file: &str) {
        let worn = self
            .in_whole_is(file)
            .and_then(|known| known.is.as_ref().ok())
            .map(|resolved| resolved.material.clone())
            .unwrap_or_default();

        let is_made = self.has_the_material_become((MAKES_IT_OF_NODES, None), file, |material| {
            for look in Material::LOOKS {
                material.leaves_unsaid(look);
            }

            material.is_made_of(Some(Nodes::begun_from(&worn)));
        });

        if is_made {
            self.opens_the_nodes(file);
        }
    }

    pub fn makes_a_material_of_nodes(&mut self, into: Option<&str>) {
        if self.is_of_a_mod() {
            self.messages.complain(&Error::SurfaceOfAModsOwn);

            return;
        }

        let mut says = MaterialFile::default();

        says.is_made_of(Some(Nodes::begun_from(&Material::default())));

        if let Some(file) = self.makes_a_material_file(into, "nodes", &says) {
            self.asks.push(Ask::OpenNodes(file));
        }
    }

    pub fn takes_it_over_as_slang(&mut self, file: &str) {
        let resolved = self
            .in_whole_is(file)
            .and_then(|known| known.is.as_ref().ok())
            .cloned()
            .unwrap_or_default();
        let made_by = resolved
            .by_nodes
            .as_ref()
            .map_or(file, |by_nodes| by_nodes.file.as_str());
        let told = self
            .document
            .as_ref()
            .and_then(|document| document.material(made_by))
            .and_then(MaterialFile::nodes)
            .map(|nodes| nodes.told(As::Read));
        let told = match told {
            Some(Ok(told)) => told,

            Some(Err(fault)) => {
                self.messages.say(Level::WARN, fault.to_string());

                return;
            }

            None => return,
        };

        let Some(named) = self.makes_a_code_file_beside(file, &told.text) else {
            return;
        };

        self.has_the_material_become((TAKES_IT_OVER, None), file, |material| {
            for (name, told) in &told.values {
                if !material.values().contains_key(name) {
                    let value = resolved.values.get(name).unwrap_or(told);

                    material.sets_a_value(name, value.clone()).ok();
                }
            }

            material.set(CODE, &Value::Text(named.clone())).ok();
        });
        self.asks.push(Ask::OpenScript(named));
    }

    pub fn goes_back_to_its_nodes(&mut self, file: &str) -> bool {
        self.has_the_material_become((GOES_BACK, None), file, showing::goes_by_its_nodes)
    }

    pub fn shows_it_as_nodes(&mut self, file: &str) -> Option<Shown> {
        let resolved = self
            .in_whole_is(file)
            .and_then(|known| known.is.as_ref().ok())
            .cloned()?;
        let code = resolved.material.code.clone();

        if code.is_empty() || resolved.by_nodes.is_some() {
            return None;
        }

        let read = self
            .where_scripts_are()
            .ok_or(NotShown::HasNoScene)
            .and_then(|roots| {
                read_as_nodes(
                    &code,
                    &resolved.values,
                    (&roots, &self.shared),
                    &self.folders.library,
                )
            });

        match read {
            Ok(read) => self.takes_on_as_nodes(file, read),

            Err(why) => {
                self.messages
                    .say(Level::WARN, format!("{code} is not shown as nodes: {why}"));

                None
            }
        }
    }

    pub fn asks_to_show_it_as_nodes(&mut self, file: &str) {
        if matches!(self.shows_it_as_nodes(file), Some(Shown::Anew)) {
            self.asks.push(Ask::OpenNodes(file.to_owned()));
        }
    }

    fn takes_on_as_nodes(&mut self, file: &str, read: Read) -> Option<Shown> {
        let Some(material) = self
            .document
            .as_ref()
            .and_then(|document| document.material(file))
        else {
            return Some(Shown::WentBack);
        };

        if read.is_what_its_nodes_tell(material) {
            if !self.goes_back_to_its_nodes(file) {
                return None;
            }

            self.messages.say(
                Level::INFO,
                "The text is what its nodes tell, so it goes by them again".to_owned(),
            );

            return Some(Shown::WentBack);
        }

        if !self.has_the_material_become((SHOWS_AS_NODES, None), file, |material| {
            read.writes_into(material);
        }) {
            return None;
        }

        let ReadAsNodes { nodes, report, .. } = read.read;

        self.messages.say(Level::INFO, report.said());
        self.noding.opens(Making::Material, file);
        self.noding.picked.chooses_all(
            nodes
                .each
                .iter()
                .filter(|(_, node)| node.is == Sort::Code)
                .map(|(id, _)| id.clone())
                .collect(),
            false,
        );

        Some(Shown::Anew)
    }

    pub fn brings_among_the_nodes(&mut self, files: Vec<PathBuf>, at: [f32; 2]) {
        let Some(file) = self.noding.open.clone() else {
            return;
        };
        let Some(first) = files.first().cloned() else {
            return;
        };

        let pictures: Vec<PathBuf> = files
            .into_iter()
            .filter(|file| {
                Kind::of(file)
                    .is_some_and(|kind| become_nodes_of(self.noding.making).contains(&kind))
            })
            .collect();
        let goes = Goes::AmongTheNodes {
            file,
            within: self.noding.within.clone(),
            at,
        };

        let begun = if pictures.is_empty() {
            Err(refused(first, NotTaken::OfAnotherKind))
        } else {
            self.bringing.begins(pictures, goes)
        };

        self.tried(begun);
    }

    pub fn adds_files_by_their_names(&mut self, found: &[Found], at: [f32; 2]) {
        let named: Vec<(Found, &'static str)> = found
            .iter()
            .map(|found| {
                let holds = holds_by_its_name(&found.file).unwrap_or(COLOUR);

                (found.clone(), holds)
            })
            .collect();

        self.adds_files(&named, at);
    }

    fn adds_files(&mut self, named: &[(Found, &'static str)], at: [f32; 2]) {
        let making = self.noding.making;
        let added = self.works_on_the_nodes((ADDS_PICTURES, None), |nodes| {
            named
                .iter()
                .filter_map(|(found, holds)| {
                    Some((&found.file, node_of_a_file(making, found, holds)?))
                })
                .enumerate()
                .map(|(nth, (file, node))| {
                    let [x, y] = as_it_lies(at);
                    let stem = words_of(file).pop().unwrap_or_default();
                    let like = std::path::Path::new(file)
                        .file_stem()
                        .map_or(stem, |stem| stem.to_string_lossy().into_owned());

                    nodes.adds(
                        Node {
                            lies: Some([x, y + nth as f64 * APART_DOWN]),
                            ..node
                        },
                        &like,
                    )
                })
                .collect::<Result<BTreeSet<Id>, NotDone>>()
        });

        if let Some(added) = added {
            self.noding.chooses_all(added, false);
        }
    }

    pub fn takes_in_a_picture_pasted(&mut self, bytes: &[u8]) {
        let Some(file) = self.noding.open.clone() else {
            return;
        };
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.picture_beside(&file, PASTED_AS)?, shelves)));
        let (path, shelves) = match place {
            Ok(place) => place,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };

        let shown = (bytes.len() <= MOST_BYTES_OF_A_PICTURE)
            .then(|| shown_in_srgb(bytes).ok())
            .flatten();
        let Some(shown) = shown else {
            self.messages
                .complain(&refused(path, NotTaken::IsNoPictureCopied));

            return;
        };
        let holds = holds_by_its_texels(&shown.pixels);

        if self.tried(filing::makes_a_picture(&path, bytes)).is_none() {
            return;
        }

        self.files.look_again();
        self.versions.looks_again();
        self.messages.say(
            Level::INFO,
            format!("Made {}", shelves.name_in_the_project(&path)),
        );

        if let Some(named) = shelves.named_by_the_scene(&path) {
            let at = self.where_it_is_pasted();

            let found = Found {
                kind: Kind::Picture,
                file: named,
            };

            self.adds_files(&[(found, holds)], at);
        }
    }
}

fn pictures_named_in(text: &str) -> Vec<PathBuf> {
    const MOST_FILES: usize = 64;

    let paths: Vec<PathBuf> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(MOST_FILES)
        .map(PathBuf::from)
        .collect();
    let are_all = paths
        .iter()
        .all(|path| Kind::of(path) == Some(Kind::Picture) && path.is_file());

    if are_all { paths } else { Vec::new() }
}

pub fn outputs_that_fit(nodes: &Nodes, to: (&Id, &str)) -> Vec<(Wire, Carries)> {
    nodes
        .each
        .iter()
        .flat_map(|(id, node)| {
            node.outputs()
                .into_iter()
                .map(|output| (nodes.wire_from(id, &output.name), output.gives))
        })
        .filter(|(wire, _)| nodes.why_not_joined(wire, to).is_none())
        .collect()
}
