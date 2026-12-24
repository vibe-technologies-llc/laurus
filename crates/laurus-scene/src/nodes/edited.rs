use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use super::{
    Carries, FILE, GIVES, HOLDS, Holds, MOST_NODES, Node, Nodes, OF, Said, Sort, TAKES, TEXT,
    USUAL, VALUE, WAY, What, Wire, may_name_a_node, may_name_what_is_taken,
};
use crate::{error::Result, id::Id, material::ALPHA_SOLID, value::Value};

const TURNS_BY_A_PICTURE: &str =
    "return degrees(atan2(up * 2.0 - 1.0, across * 2.0 - 1.0)) + more;";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDone {
    IsNotThere,
    IsNoName,
    IsTaken,
    WouldLeadBack,
    TooMany,
    Wrong(What),
    CannotBeGrouped,
    CannotBeCopied,
    CannotBeJoined,
    IsWhatIsWorn,
    IsNoGroup,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copied(pub Nodes);

impl fmt::Display for NotDone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IsNotThere => formatter.write_str("that node is not there any more"),

            Self::IsNoName => formatter.write_str(
                "A name is small letters, digits and single dashes, and begins with a letter",
            ),

            Self::IsTaken => formatter.write_str("Another node is called that"),

            Self::WouldLeadBack => {
                formatter.write_str("what a node gives cannot lead back to that node")
            }

            Self::TooMany => write!(formatter, "there can be no more than {MOST_NODES} nodes"),
            Self::Wrong(what) => what.fmt(formatter),

            Self::CannotBeGrouped => {
                formatter.write_str("none of what is chosen can lie in a group")
            }

            Self::CannotBeCopied => {
                formatter.write_str("the clipboard holds neither nodes nor pictures")
            }

            Self::CannotBeJoined => formatter.write_str("nothing of that node fits there"),

            Self::IsWhatIsWorn => {
                formatter.write_str("the node that says which surface is worn stays")
            }

            Self::IsNoGroup => formatter.write_str("no group is chosen to be taken apart"),
        }
    }
}

fn numbered(like: &str, is_free: impl Fn(&str) -> bool) -> Option<Id> {
    let stem = like.trim_end_matches(|last: char| last.is_ascii_digit());
    let stem = stem.trim_end_matches('-');
    let stem = if may_name_a_node(stem) { stem } else { "node" };

    [like.to_owned()]
        .into_iter()
        .filter(|name| may_name_a_node(name))
        .chain([stem.to_owned()])
        .chain((2..=MOST_NODES * 2).map(|number| format!("{stem}-{number}")))
        .find(|name| is_free(name))
        .and_then(|name| Id::new(&name))
}

fn kept_as_a_name(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|letter| {
            let letter = letter.to_ascii_lowercase();

            if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
                letter
            } else {
                '-'
            }
        })
        .collect();

    let kept: Vec<&str> = kept.split('-').filter(|part| !part.is_empty()).collect();

    kept.join("-")
        .trim_start_matches(|first: char| !first.is_ascii_lowercase())
        .chars()
        .take(24)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
}

impl Copied {
    pub fn written(&self) -> String {
        let nodes = toml::Table::from_iter([("nodes".to_owned(), self.0.table().into())]);

        nodes.to_string()
    }

    pub fn read(text: &str) -> Result<Self> {
        let table: toml::Table = text
            .parse()
            .map_err(|source| crate::error::Error::NotText {
                source: Box::new(source),
            })?;

        let nodes = table
            .get("nodes")
            .and_then(toml::Value::as_table)
            .cloned()
            .ok_or(crate::error::Error::NodesAreNoTable)?;

        Nodes::read(nodes).map(Self)
    }
}

impl Nodes {
    pub fn plain_effect() -> Self {
        let emitter = [("births", "goes"), ("motion", "rises"), ("look", "looks")]
            .into_iter()
            .filter_map(|(socket, from)| Some((socket, Wire::first_of(Id::new(from)?))))
            .fold(Node::new(Sort::Emitter), |emitter, (socket, wire)| {
                emitter.saying(socket, wire)
            });
        let fades = Id::new("fades").map(Wire::first_of);
        let looks = Node::new(Sort::Looks);

        let each = [
            ("puffs", emitter),
            ("goes", Node::new(Sort::Births)),
            ("rises", Node::new(Sort::Moves)),
            (
                "looks",
                match fades {
                    Some(fades) => looks.saying(super::OPACITY, fades),
                    None => looks,
                },
            ),
            (
                "fades",
                Node::new(Sort::LifeCurve).saying(
                    super::STOPS,
                    Said::Stops(vec![
                        [0.0, 0.0, 0.0, 0.0],
                        [0.25, 0.4, 0.0, 0.0],
                        [1.0, 0.0, 0.0, 0.0],
                    ]),
                ),
            ),
        ];

        Self {
            each: each
                .into_iter()
                .filter_map(|(id, node)| Some((Id::new(id)?, node)))
                .collect(),
        }
    }

    pub fn plain() -> Self {
        let at = |across: f64, node: Node| Node {
            lies: Some([across, 0.0]),
            ..node
        };
        let id = |name: &str| Id::new(name);
        let mut nodes = Self::default();

        if let (Some(surface), Some(end)) = (id("surface"), id("end")) {
            nodes.each.insert(
                end,
                at(super::ACROSS_A_COLUMN, Node::new(Sort::End))
                    .saying("surface", Wire::first_of(surface.clone())),
            );
            nodes
                .each
                .insert(surface, at(0.0, Node::new(Sort::Surface)));
        }

        nodes
    }

    pub fn free_name(&self, like: &str) -> Option<Id> {
        numbered(&kept_as_a_name(like), |name| {
            Id::new(name).is_some_and(|id| !self.each.contains_key(&id))
        })
    }

    pub fn adds(&mut self, node: Node, like: &str) -> std::result::Result<Id, NotDone> {
        let id = self.free_name(like).ok_or(NotDone::TooMany)?;

        self.each.insert(id.clone(), node);

        Ok(id)
    }

    pub fn why_not_called(&self, id: &Id, anew: &str) -> Option<NotDone> {
        if id.as_str() == anew {
            return None;
        }

        let is_taken_from_outside = self
            .get(id)
            .is_some_and(|node| node.is == Sort::Takes && !may_name_what_is_taken(anew));

        if !may_name_a_node(anew) || is_taken_from_outside {
            return Some(NotDone::IsNoName);
        }

        Id::new(anew)
            .is_none_or(|anew| self.each.contains_key(&anew))
            .then_some(NotDone::IsTaken)
    }

    pub fn calls(&mut self, id: &Id, anew: &str) -> std::result::Result<Id, NotDone> {
        if let Some(why) = self.why_not_called(id, anew) {
            return Err(why);
        }

        let anew = Id::new(anew).ok_or(NotDone::IsNoName)?;
        let node = self.each.remove(id).ok_or(NotDone::IsNotThere)?;

        self.each.insert(anew.clone(), node);

        for node in self.each.values_mut() {
            for said in node.says.values_mut() {
                if let Said::Wire(wire) = said
                    && wire.from == *id
                {
                    wire.from = anew.clone();
                }
            }
        }

        Ok(anew)
    }

    pub fn outside_follows(&mut self, group: &Id, [before, anew]: [&Id; 2], is: Sort) {
        if is == Sort::Takes
            && let Some(node) = self.each.get_mut(group)
            && let Some(said) = node.says.remove(before.as_str())
        {
            node.says.insert(anew.to_string(), said);
        }

        if is != Sort::Gives {
            return;
        }

        for node in self.each.values_mut() {
            for said in node.says.values_mut() {
                if let Said::Wire(wire) = said
                    && wire.from == *group
                    && wire.gives.as_deref() == Some(before.as_str())
                {
                    wire.gives = Some(anew.to_string());
                }
            }
        }
    }

    pub fn wire_from(&self, id: &Id, output: &str) -> Wire {
        let is_plainly_its_first = self.get(id).is_some_and(|node| {
            node.is != Sort::Group && node.output(None).is_some_and(|first| first.name == output)
        });

        Wire {
            from: id.clone(),
            gives: (!is_plainly_its_first).then(|| output.to_owned()),
        }
    }

    pub fn why_not_joined(&self, wire: &Wire, (to, socket): (&Id, &str)) -> Option<NotDone> {
        self.joined(wire, (to, socket)).err()
    }

    fn joined(&self, wire: &Wire, (to, socket): (&Id, &str)) -> std::result::Result<Node, NotDone> {
        let node = self.get(to).ok_or(NotDone::IsNotThere)?;

        if self.is_reached_from(to, &wire.from) {
            return Err(NotDone::WouldLeadBack);
        }

        let Some(what) = self.wrong_wire(node, socket, wire) else {
            return Ok(node.clone().saying(socket, wire.clone()));
        };

        let (What::DoesNotJoin { gives, .. }, Some(Holds::OneOf(choices))) =
            (&what, node.is.about().setting(OF).map(|of| of.holds))
        else {
            return Err(NotDone::Wrong(what));
        };

        if !choices.contains(&gives.name()) {
            return Err(NotDone::Wrong(what));
        }

        let anew = node
            .clone()
            .saying(OF, gives.name())
            .saying(socket, wire.clone());
        let fits = anew
            .wires()
            .all(|(socket, wire)| self.wrong_wire(&anew, socket, wire).is_none())
            && self.still_joins(to, &anew);

        fits.then_some(anew).ok_or(NotDone::Wrong(what))
    }

    fn still_joins(&self, id: &Id, anew: &Node) -> bool {
        self.each.values().all(|node| {
            node.wires()
                .filter(|(_, wire)| wire.from == *id)
                .all(|(socket, wire)| {
                    node.socket(socket)
                        .zip(anew.output(wire.gives.as_deref()))
                        .is_some_and(|(socket, output)| socket.accepts(output.gives))
                })
        })
    }

    pub fn joins(&mut self, wire: &Wire, to: (&Id, &str)) -> std::result::Result<(), NotDone> {
        let node = self.joined(wire, to)?;

        self.each.insert(to.0.clone(), node);

        Ok(())
    }

    pub fn socket_for(&self, wire: &Wire, to: &Id) -> Option<String> {
        let node = self.get(to)?;
        let mut fits: Vec<String> = node
            .sockets()
            .into_iter()
            .map(|socket| socket.name.into_owned())
            .filter(|socket| self.why_not_joined(wire, (to, socket)).is_none())
            .collect();

        fits.sort_by_key(|socket| node.wire(socket).is_some());

        let gives = self.get(&wire.from)?.output(wire.gives.as_deref())?;

        fits.iter()
            .find(|socket| **socket == gives.name && node.wire(socket).is_none())
            .or(fits.first())
            .cloned()
    }

    pub fn cuts(&mut self, id: &Id, socket: &str) {
        if let Some(node) = self.each.get_mut(id)
            && node.wire(socket).is_some()
        {
            node.says.remove(socket);
        }
    }

    pub fn cuts_what_is_wrong(&mut self) {
        let wrong: Vec<(Id, String)> = self
            .each
            .iter()
            .flat_map(|(id, node)| {
                node.wires()
                    .filter(|(socket, wire)| self.wrong_wire(node, socket, wire).is_some())
                    .map(|(socket, _)| (id.clone(), socket.to_owned()))
                    .collect::<Vec<_>>()
            })
            .collect();

        for (id, socket) in wrong {
            self.cuts(&id, &socket);
        }

        for node in self.each.values_mut() {
            if !matches!(node.is, Sort::Code | Sort::Group) {
                continue;
            }

            let sockets: BTreeSet<String> = node
                .sockets()
                .into_iter()
                .map(|socket| socket.name.into_owned())
                .collect();
            let about = node.is.about();

            node.says
                .retain(|name, _| about.setting(name).is_some() || sockets.contains(name));
        }
    }

    pub fn removes(&mut self, ids: &BTreeSet<Id>) {
        self.each
            .retain(|id, node| !ids.contains(id) || node.is == Sort::End);

        let left: BTreeSet<Id> = self.each.keys().cloned().collect();

        for node in self.each.values_mut() {
            node.says
                .retain(|_, said| !matches!(said, Said::Wire(wire) if !left.contains(&wire.from)));
        }
    }

    pub fn copies(&self, ids: &BTreeSet<Id>) -> Copied {
        let laid = self.laid();
        let each: BTreeMap<Id, Node> = self
            .each
            .iter()
            .filter(|(id, node)| ids.contains(id) && node.is != Sort::End)
            .map(|(id, node)| {
                let mut node = node.clone();

                node.lies = laid.get(id).copied();
                node.says.retain(
                    |_, said| !matches!(said, Said::Wire(wire) if !ids.contains(&wire.from)),
                );

                (id.clone(), node)
            })
            .collect();

        Copied(Self { each })
    }

    pub fn takes_in(
        &mut self,
        Copied(copied): &Copied,
        by: [f64; 2],
        within_a_group: bool,
    ) -> std::result::Result<BTreeSet<Id>, NotDone> {
        let mut called: BTreeMap<Id, Id> = BTreeMap::new();

        for (id, node) in &copied.each {
            if node.is == Sort::End || node.is.is_only_within_a_group() && !within_a_group {
                continue;
            }

            let mut node = node.clone();

            node.lies = node
                .lies
                .map(|[across, down]| [across + by[0], down + by[1]]);

            let anew = self.adds(node, id.as_str())?;

            called.insert(id.clone(), anew);
        }

        for anew in called.values() {
            if let Some(node) = self.each.get_mut(anew) {
                node.says.retain(|_, said| match said {
                    Said::Wire(wire) => called.get(&wire.from).is_some_and(|anew| {
                        wire.from = anew.clone();
                        true
                    }),
                    _ => true,
                });
            }
        }

        Ok(called.into_values().collect())
    }

    pub fn groups(&mut self, ids: &BTreeSet<Id>) -> std::result::Result<Id, NotDone> {
        let laid = self.laid();
        let chosen: BTreeSet<Id> = ids
            .iter()
            .filter(|id| {
                self.get(id)
                    .is_some_and(|node| node.is != Sort::End && !node.is.is_only_within_a_group())
            })
            .cloned()
            .collect();

        let corner = chosen
            .iter()
            .filter_map(|id| laid.get(id))
            .copied()
            .reduce(|one, other| [one[0].min(other[0]), one[1].min(other[1])])
            .ok_or(NotDone::CannotBeGrouped)?;

        let mut within = Self {
            each: chosen
                .iter()
                .filter_map(|id| {
                    let mut node = self.each.get(id)?.clone();

                    node.lies = laid.get(id).copied();

                    Some((id.clone(), node))
                })
                .collect(),
        };
        let mut group = Node {
            lies: Some(corner),
            ..Node::new(Sort::Group)
        };
        let mut brought: BTreeMap<Wire, Id> = BTreeMap::new();
        let mut down = corner[1];

        for id in &chosen {
            let Some(node) = self.get(id) else { continue };

            for (socket, wire) in node.wires() {
                if chosen.contains(&wire.from) {
                    continue;
                }

                let inner = match brought.get(wire) {
                    Some(inner) => inner.clone(),

                    None => {
                        let gives = self
                            .get(&wire.from)
                            .and_then(|from| from.output(wire.gives.as_deref()))
                            .map_or(Carries::Number, |output| output.gives);
                        let taken = Node {
                            lies: Some([corner[0] - super::ACROSS_A_COLUMN, down]),
                            ..Node::new(Sort::Takes).saying(OF, gives.name())
                        };
                        let inner = within.adds(taken, &named_for_what_is_taken(wire))?;

                        down += super::DOWN_A_ROW * 3.0;
                        group.says.insert(inner.to_string(), wire.clone().into());
                        brought.insert(wire.clone(), inner.clone());
                        inner
                    }
                };

                if let Some(node) = within.each.get_mut(id) {
                    node.says
                        .insert(socket.to_owned(), Wire::first_of(inner).into());
                }
            }
        }

        let farthest = chosen
            .iter()
            .filter_map(|id| Some(laid.get(id)?[0]))
            .fold(corner[0], f64::max);
        let mut given: BTreeMap<Wire, Id> = BTreeMap::new();
        let mut down = corner[1];
        let read_outside: Vec<(Id, String, Wire)> = self
            .each
            .iter()
            .filter(|(id, _)| !chosen.contains(*id))
            .flat_map(|(id, node)| {
                node.wires()
                    .filter(|(_, wire)| chosen.contains(&wire.from))
                    .map(|(socket, wire)| (id.clone(), socket.to_owned(), wire.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();

        self.each.retain(|id, _| !chosen.contains(id));

        let name = self
            .free_name(if chosen.len() == 1 {
                chosen.first().map_or("group", Id::as_str)
            } else {
                "group"
            })
            .ok_or(NotDone::TooMany)?;

        for (id, socket, wire) in read_outside {
            let inner = match given.get(&wire) {
                Some(inner) => inner.clone(),

                None => {
                    let gives = within
                        .get(&wire.from)
                        .and_then(|from| from.output(wire.gives.as_deref()))
                        .map_or(Carries::Number, |output| output.gives);
                    let gives = Node {
                        lies: Some([farthest + super::ACROSS_A_COLUMN, down]),
                        ..Node::new(Sort::Gives)
                            .saying(OF, gives.name())
                            .saying(VALUE, wire.clone())
                    };
                    let inner = within.adds(gives, &format!("{}-out", wire.from))?;

                    down += super::DOWN_A_ROW * 3.0;
                    given.insert(wire.clone(), inner.clone());
                    inner
                }
            };

            if let Some(node) = self.each.get_mut(&id) {
                node.says.insert(
                    socket,
                    Wire {
                        from: name.clone(),
                        gives: Some(inner.to_string()),
                    }
                    .into(),
                );
            }
        }

        group.within = within;
        self.each.insert(name.clone(), group);

        Ok(name)
    }

    pub fn ungroups(&mut self, id: &Id) -> std::result::Result<BTreeSet<Id>, NotDone> {
        let group = self
            .get(id)
            .filter(|node| node.is == Sort::Group)
            .cloned()
            .ok_or(NotDone::IsNotThere)?;

        self.each.remove(id);

        let mut called: BTreeMap<Id, Id> = BTreeMap::new();

        for (inner, node) in &group.within.each {
            if !node.is.is_only_within_a_group() {
                called.insert(inner.clone(), self.adds(node.clone(), inner.as_str())?);
            }
        }

        let stands_for = |wire: &Wire| -> Option<Said> {
            if let Some(anew) = called.get(&wire.from) {
                return Some(
                    Wire {
                        from: anew.clone(),
                        gives: wire.gives.clone(),
                    }
                    .into(),
                );
            }

            group
                .within
                .get(&wire.from)
                .filter(|node| node.is == Sort::Takes)
                .and_then(|_| group.says.get(wire.from.as_str()).cloned())
        };

        for anew in called.values() {
            if let Some(node) = self.each.get_mut(anew) {
                settle(node, |_| true, &stands_for);
            }
        }

        let outward = |wire: &Wire| -> Option<Said> {
            let inner = Id::new(wire.gives.as_deref()?)?;

            match group.within.get(&inner)?.says.get(VALUE)? {
                Said::Wire(wire) => stands_for(wire),
                said => Some(said.clone()),
            }
        };

        for (other, node) in &mut self.each {
            if !called.values().any(|anew| anew == other) {
                settle(node, |wire| wire.from == *id, &outward);
            }
        }

        self.cuts_what_is_wrong();

        Ok(called.into_values().collect())
    }

    pub fn begun_from(says: &crate::material::Material) -> Self {
        let mut nodes = Self::plain();
        let Some(surface) = Id::new("surface") else {
            return nodes;
        };
        let mut down = -40.0;

        let mut joins = |nodes: &mut Self, node: Node, like: &str, sockets: &[(&str, &str)]| {
            let node = Node {
                lies: Some([-super::ACROSS_A_COLUMN * 1.2, down]),
                ..node
            };

            down += 200.0;

            let id = nodes.adds(node, like).ok()?;

            for (gives, socket) in sockets {
                nodes
                    .joins(
                        &Wire {
                            from: id.clone(),
                            gives: Some((*gives).to_owned()),
                        },
                        (&surface, socket),
                    )
                    .ok();
            }

            Some(id)
        };
        let picture = |file: &str, holds: &str| {
            Node::new(Sort::Picture)
                .saying(FILE, file)
                .saying(HOLDS, holds)
        };

        let has_holes = says.alpha != ALPHA_SOLID;

        if says.colour_picture.is_empty() {
            joins(
                &mut nodes,
                Node::new(Sort::Colour).saying(USUAL, says.colour.map(crate::value::as_it_is_said)),
                "colour",
                &[(VALUE, "colour")],
            );
        } else {
            joins(
                &mut nodes,
                picture(&says.colour_picture, super::HOLDS_COLOUR),
                "colours",
                if has_holes {
                    &[("colour", "colour"), ("alpha", super::OPACITY)]
                } else {
                    &[("colour", "colour")]
                },
            );
        }

        if !says.finish_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.finish_picture, super::HOLDS_FINISH),
                "finish",
                &[("roughness", "roughness"), ("metal", "metal")],
            );
        }

        if !says.relief_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.relief_picture, super::HOLDS_RELIEF)
                    .saying("strength", crate::value::as_it_is_said(says.stands_out)),
                "relief",
                &[("normal", "normal")],
            );
        }

        if !says.occlusion_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.occlusion_picture, super::HOLDS_DATA),
                "occlusion",
                &[(VALUE, "occlusion")],
            );
        }

        if !says.glow_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.glow_picture, super::HOLDS_COLOUR),
                "glow",
                &[("colour", "glow")],
            );
        }

        let has_a_sheen = says.sheen.iter().any(|part| *part > 0.0);

        if has_a_sheen && !says.sheen_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.sheen_picture, super::HOLDS_COLOUR),
                "sheen",
                &[("colour", super::SHEEN), ("alpha", super::SHEEN_ROUGHNESS)],
            );
        }

        let seeps = says.seeps > 0.0;
        let [red, green, blue] = says.seeps_millimetres.map(crate::value::as_it_is_said);

        if seeps && !says.seeps_picture.is_empty() {
            let pictured = joins(
                &mut nodes,
                picture(&says.seeps_picture, super::HOLDS_COLOUR),
                "seeping",
                &[("alpha", super::SEEPS)],
            );
            let times = joins(
                &mut nodes,
                Node::new(Sort::Reckon)
                    .saying(WAY, "multiply")
                    .saying(OF, "three")
                    .saying("b", [red, green, blue]),
                "millimetres",
                &[(VALUE, super::SEEPS_MILLIMETRES)],
            );

            if let Some((from, times)) = pictured.zip(times) {
                let colours = Wire {
                    from,
                    gives: Some("colour".to_owned()),
                };

                nodes.joins(&colours, (&times, "a")).ok();
            }
        }

        if seeps && !says.seeps_forward_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.seeps_forward_picture, super::HOLDS_DATA),
                "ahead",
                &[(VALUE, super::SEEPS_FORWARD)],
            );
        }

        let is_coated = says.coat > 0.0;
        let has_a_grain = says.grain > 0.0;

        if is_coated && !says.coat_picture.is_empty() {
            let coat = joins(
                &mut nodes,
                picture(&says.coat_picture, super::HOLDS_CHANNELS),
                "coat",
                &[],
            );

            for (channel, times, socket) in [
                ("red", says.coat, super::COAT),
                ("green", says.coat_roughness, super::COAT_ROUGHNESS),
            ] {
                multiplied(
                    &mut nodes,
                    &mut joins,
                    (coat.as_ref(), channel),
                    times,
                    socket,
                );
            }
        }

        if is_coated && !says.coat_relief_picture.is_empty() {
            joins(
                &mut nodes,
                picture(&says.coat_relief_picture, super::HOLDS_RELIEF).saying(
                    "strength",
                    crate::value::as_it_is_said(says.coat_stands_out),
                ),
                "coat-relief",
                &[("normal", super::COAT_NORMAL)],
            );
        }

        if has_a_grain && !says.grain_picture.is_empty() {
            let grain = joins(
                &mut nodes,
                picture(&says.grain_picture, super::HOLDS_CHANNELS),
                "grain",
                &[],
            );

            multiplied(
                &mut nodes,
                &mut joins,
                (grain.as_ref(), "blue"),
                says.grain,
                super::GRAIN,
            );

            let number = |named: &str| (named.to_owned(), Carries::Number);
            let turned = joins(
                &mut nodes,
                Node::new(Sort::Code)
                    .saying(
                        TAKES,
                        Said::Named(["across", "up", "more"].map(number).to_vec()),
                    )
                    .saying(GIVES, "number")
                    .saying(TEXT, TURNS_BY_A_PICTURE)
                    .saying("more", crate::value::as_it_is_said(says.grain_turned)),
                "runs",
                &[(VALUE, super::GRAIN_TURNED)],
            );

            if let Some((from, turned)) = grain.zip(turned) {
                for (channel, socket) in [("red", "across"), ("green", "up")] {
                    let wire = Wire {
                        from: from.clone(),
                        gives: Some(channel.to_owned()),
                    };

                    nodes.joins(&wire, (&turned, socket)).ok();
                }
            }
        }

        if let Some(node) = nodes.each.get_mut(&surface) {
            for (socket, number) in [
                ("roughness", says.roughness),
                ("metal", says.metal),
                ("nits", says.nits),
            ] {
                if node.wire(socket).is_none() {
                    node.says.insert(
                        socket.to_owned(),
                        Value::Number(crate::value::as_it_is_said(number)).into(),
                    );
                }
            }

            if node.wire("glow").is_none() && says.nits > 0.0 {
                node.says.insert(
                    "glow".to_owned(),
                    says.glow.map(crate::value::as_it_is_said).into(),
                );
            }

            if has_a_sheen && node.wire(super::SHEEN).is_none() {
                node.says.insert(
                    super::SHEEN.to_owned(),
                    says.sheen.map(crate::value::as_it_is_said).into(),
                );
            }

            if seeps && node.wire(super::SEEPS_MILLIMETRES).is_none() {
                node.says.insert(
                    super::SEEPS_MILLIMETRES.to_owned(),
                    [red, green, blue].into(),
                );
            }

            for (socket, is_said, number) in [
                (super::SEEPS, seeps, says.seeps),
                (super::SEEPS_FORWARD, seeps, says.seeps_forward),
                (super::SHEEN_ROUGHNESS, has_a_sheen, says.sheen_roughness),
                (super::COAT, is_coated, says.coat),
                (super::COAT_ROUGHNESS, is_coated, says.coat_roughness),
                (super::GRAIN, has_a_grain, says.grain),
                (super::GRAIN_TURNED, has_a_grain, says.grain_turned),
                (super::OPACITY, has_holes, says.opacity),
                (
                    super::LETS_THROUGH,
                    says.lets_through > 0.0,
                    says.lets_through,
                ),
            ] {
                if is_said && node.wire(socket).is_none() {
                    node.says.insert(
                        socket.to_owned(),
                        Value::Number(crate::value::as_it_is_said(number)).into(),
                    );
                }
            }
        }

        nodes
    }
}

fn multiplied(
    nodes: &mut Nodes,
    joins: &mut impl FnMut(&mut Nodes, Node, &str, &[(&str, &str)]) -> Option<Id>,
    (from, channel): (Option<&Id>, &str),
    times: f32,
    socket: &str,
) {
    let reckons = joins(
        nodes,
        Node::new(Sort::Reckon)
            .saying(WAY, "multiply")
            .saying(OF, "number")
            .saying("b", crate::value::as_it_is_said(times)),
        &socket.replace('_', "-"),
        &[(VALUE, socket)],
    );

    if let Some((from, reckons)) = from.zip(reckons) {
        let wire = Wire {
            from: from.clone(),
            gives: Some(channel.to_owned()),
        };

        nodes.joins(&wire, (&reckons, "a")).ok();
    }
}

fn named_for_what_is_taken(wire: &Wire) -> String {
    let named = wire
        .gives
        .as_deref()
        .filter(|gives| !gives.contains('_') && may_name_what_is_taken(gives) && *gives != VALUE)
        .unwrap_or(wire.from.as_str());

    if may_name_what_is_taken(named) {
        named.to_owned()
    } else {
        "taken".to_owned()
    }
}

fn settle(
    node: &mut Node,
    is_meant: impl Fn(&Wire) -> bool,
    stands_for: &impl Fn(&Wire) -> Option<Said>,
) {
    node.says = std::mem::take(&mut node.says)
        .into_iter()
        .filter_map(|(socket, said)| match &said {
            Said::Wire(wire) if is_meant(wire) => Some((socket, stands_for(wire)?)),
            _ => Some((socket, said)),
        })
        .collect();
}
