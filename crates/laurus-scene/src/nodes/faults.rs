use std::{collections::BTreeSet, fmt};

use super::{Carries, HOLDS, Making, Node, Nodes, OF, READS, Sort, Wire};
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
    HasNoEmitter,
    IsOfAnother(Making),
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
    IsSettledAtItsBirth {
        socket: String,
    },
    IsTheSameForAll {
        socket: String,
    },
    StrikesAndKeepsNoWay,
    NothingItStrikes,
    LetsAnotherGoAsItStrikes,
    WasLetGoByAStrike,
    IsLetGoTooDeep {
        most: usize,
    },
    LetsTooManyGo {
        most: usize,
    },
    NamesNoEffect {
        file: String,
    },
    IsWithinItself {
        file: String,
    },
    IsNotLetGoByAnother,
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

            Self::HasNoEmitter => formatter.write_str("no emitter lets anything go"),

            Self::IsOfAnother(Making::Material) => {
                formatter.write_str("it means something in a material alone")
            }

            Self::IsOfAnother(Making::Effect) => {
                formatter.write_str("it means something in an effect alone")
            }

            Self::IsSettledAtItsBirth { socket } => write!(
                formatter,
                "its {socket} is settled as one is let go, and what is wired to it changes through a life"
            ),

            Self::IsTheSameForAll { socket } => write!(
                formatter,
                "its {socket} is the same for all it lets go, and what is wired to it differs from one to the next"
            ),

            Self::StrikesAndKeepsNoWay => formatter.write_str(
                "what strikes things keeps nothing of its way, so it lets others go only at its birth or as it strikes",
            ),

            Self::NothingItStrikes => formatter.write_str(
                "what lets these go passes through everything, so it never strikes",
            ),

            Self::LetsAnotherGoAsItStrikes => {
                formatter.write_str("another emitter is let go already as that one strikes")
            }

            Self::WasLetGoByAStrike => {
                formatter.write_str("what a strike lets go lets nothing go itself")
            }

            Self::IsLetGoTooDeep { most } => write!(
                formatter,
                "more than {most} let one another go, one after another"
            ),

            Self::LetsTooManyGo { most } => {
                write!(formatter, "an effect has no more than {most} emitters")
            }

            Self::NamesNoEffect { file } if file.is_empty() => {
                formatter.write_str("it names no effect")
            }

            Self::NamesNoEffect { file } => {
                write!(formatter, "{file} is no effect that can be read")
            }

            Self::IsWithinItself { file } => write!(formatter, "{file} is made of itself"),

            Self::IsNotLetGoByAnother => formatter.write_str(
                "another effect lets go by what it says itself, unless something of another emitter lets it go",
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

    pub(crate) fn wrong_wire(&self, node: &Node, socket: &str, wire: &Wire) -> Option<What> {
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

    fn found_within(&self, making: Making, around: Option<&Id>, faults: &mut Vec<Fault>) {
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

            let carries_what_is_of_another = matches!(node.is, Sort::Takes | Sort::Gives)
                && Carries::named(&node.text(OF)).is_some_and(|carries| !carries.is_of(making));

            if !node.is.is_of(making) || carries_what_is_of_another {
                says(What::IsOfAnother(match making {
                    Making::Material => Making::Effect,
                    Making::Effect => Making::Material,
                }));

                continue;
            }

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

            node.within.found_within(making, Some(&full), faults);
        }
    }

    pub fn faults(&self) -> Vec<Fault> {
        self.faults_of(Making::Material)
    }

    pub fn faults_of(&self, making: Making) -> Vec<Fault> {
        let mut faults = Vec::new();

        let ends = match making {
            Making::Material => self.end().is_some(),
            Making::Effect => self.lets_some_go(),
        };

        if !ends {
            faults.push(Fault {
                at: None,
                what: match making {
                    Making::Material => What::HasNoEnd,
                    Making::Effect => What::HasNoEmitter,
                },
            });
        }

        self.found_within(making, None, &mut faults);
        faults
    }

    fn lets_some_go(&self) -> bool {
        self.each.values().any(|node| {
            matches!(node.is, Sort::Emitter | Sort::Effect) || node.within.lets_some_go()
        })
    }
}
