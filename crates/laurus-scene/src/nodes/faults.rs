use std::{collections::BTreeSet, fmt};

use super::{Carries, HOLDS, Node, Nodes, READS, Sort, Wire};
use crate::id::Id;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    NoSuchNode {
        socket: String,
        from: Id,
    },
    NoSuchOutput {
        socket: String,
        wire: Wire,
    },
    NoSuchSocket {
        socket: String,
    },
    DoesNotJoin {
        socket: String,
        gives: Carries,
        takes: Carries,
    },
    NothingIsWired {
        socket: String,
    },
    LeadsBackToItself,
    HasNoEnd,
    IsASecondEnd,
    LiesWithinAGroup,
    LiesOutsideAGroup,
    RangeIsNone,
    ReadsNoValue,
    IsNoPictureOfThat,
    OffersTooMuch {
        most: usize,
    },
    GoesOnTooLong {
        most: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub at: Option<Id>,
    pub what: What,
}

impl fmt::Display for What {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchNode { socket, from } => {
                write!(
                    formatter,
                    "{from} is wired to its {socket}, and there is no such node"
                )
            }

            Self::NoSuchOutput { socket, wire } => {
                write!(
                    formatter,
                    "{wire} is wired to its {socket}, and that node gives no such thing"
                )
            }

            Self::NoSuchSocket { socket } => write!(formatter, "it takes nothing called {socket}"),

            Self::DoesNotJoin {
                socket,
                gives,
                takes,
            } => write!(
                formatter,
                "its {socket} takes {takes}, and {gives} is wired to it"
            ),

            Self::NothingIsWired { socket } => {
                write!(formatter, "its {socket} needs something wired to it")
            }

            Self::LeadsBackToItself => formatter.write_str("its wires lead back to itself"),
            Self::HasNoEnd => formatter.write_str("no node says which surface is worn"),

            Self::IsASecondEnd => {
                formatter.write_str("another node says already which surface is worn")
            }

            Self::LiesWithinAGroup => formatter.write_str("it cannot lie within a group"),

            Self::LiesOutsideAGroup => {
                formatter.write_str("it means something within a group alone")
            }

            Self::RangeIsNone => formatter.write_str("the most it can be is not above the least"),

            Self::ReadsNoValue => {
                formatter.write_str("it does not say yet which shared value it reads")
            }

            Self::IsNoPictureOfThat => {
                formatter.write_str("the picture wired to it holds something else than it says")
            }

            Self::OffersTooMuch { most } => write!(
                formatter,
                "it is past the {most} values and pictures a material can offer"
            ),

            Self::GoesOnTooLong { most } => {
                write!(
                    formatter,
                    "more than {most} nodes stand one after another here"
                )
            }
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.at {
            Some(at) => write!(formatter, "{at}: {}", self.what),
            None => self.what.fmt(formatter),
        }
    }
}

impl Nodes {
    pub fn is_reached_from(&self, id: &Id, from: &Id) -> bool {
        let mut left = vec![from];
        let mut seen = BTreeSet::new();

        while let Some(next) = left.pop() {
            if next == id {
                return true;
            }

            if seen.insert(next)
                && let Some(node) = self.get(next)
            {
                left.extend(node.wires().map(|(_, wire)| &wire.from));
            }
        }

        false
    }

    pub(super) fn wrong_wire(&self, node: &Node, socket: &str, wire: &Wire) -> Option<What> {
        let socket = socket.to_owned();

        let Some(takes) = node.socket(&socket) else {
            return Some(What::NoSuchSocket { socket });
        };
        let Some(from) = self.get(&wire.from) else {
            return Some(What::NoSuchNode {
                socket,
                from: wire.from.clone(),
            });
        };
        let Some(output) = from.output(wire.gives.as_deref()) else {
            return Some(What::NoSuchOutput {
                socket,
                wire: wire.clone(),
            });
        };

        if !takes.accepts(output.gives) {
            return Some(What::DoesNotJoin {
                socket,
                gives: output.gives,
                takes: takes.takes,
            });
        }

        let reads_another =
            node.is == Sort::Picture && takes.takes == Carries::Picture && from.is == Sort::Picture;

        (reads_another && from.text(HOLDS) != node.text(HOLDS)).then_some(What::IsNoPictureOfThat)
    }

    fn found_within(&self, around: Option<&Id>, faults: &mut Vec<Fault>) {
        let ends = self
            .each
            .iter()
            .filter(|(_, node)| node.is == Sort::End)
            .map(|(id, _)| id)
            .skip(usize::from(around.is_none()));
        let seconds: BTreeSet<&Id> = ends.collect();

        for (id, node) in &self.each {
            let full = around
                .and_then(|around| id.within(around))
                .unwrap_or_else(|| id.clone());

            let mut says = |what| {
                faults.push(Fault {
                    at: Some(full.clone()),
                    what,
                });
            };

            if seconds.contains(id) {
                says(if around.is_some() {
                    What::LiesWithinAGroup
                } else {
                    What::IsASecondEnd
                });
            }

            if around.is_none() && node.is.is_only_within_a_group() {
                says(What::LiesOutsideAGroup);
            }

            if node.is == Sort::Number && node.number("least") >= node.number("most") {
                says(What::RangeIsNone);
            }

            if node.is == Sort::Shared && node.text(READS).is_empty() {
                says(What::ReadsNoValue);
            }

            for (socket, wire) in node.wires() {
                if let Some(what) = self.wrong_wire(node, socket, wire) {
                    says(what);
                }
            }

            if node
                .wires()
                .any(|(_, wire)| self.is_reached_from(id, &wire.from))
            {
                says(What::LeadsBackToItself);
            }

            node.within.found_within(Some(&full), faults);
        }
    }

    pub fn faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();

        if self.end().is_none() {
            faults.push(Fault {
                at: None,
                what: What::HasNoEnd,
            });
        }

        self.found_within(None, &mut faults);
        faults
    }
}
